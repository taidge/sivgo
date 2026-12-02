use salvo::http::StatusCode;
use salvo::test::{ResponseExt, TestClient};
use serde_json::{json, Value};
use sivgo_web::{
    assets::AssetStore, config::ServerConfig, models::*, preferences::PreferencesStore,
    router::create_router, store::Store,
};
use std::sync::{Arc, Barrier};

#[test]
fn only_authorized_reads_touch_direct_shares_and_expired_grants_cannot_save() {
    let db = Store::new();
    let owner = db
        .create_user("owner@example.org", "owner", "hash")
        .unwrap();
    let guest = db
        .create_user("guest@example.org", "guest", "hash")
        .unwrap();
    let doc = db.create_document(owner.id, "demo", "<svg/>").unwrap();
    let share = db
        .create_share(
            doc.id,
            owner.id,
            Some(guest.id),
            SharePermission::View,
            None,
        )
        .unwrap();
    assert!(db.resolve_share(&share.token, None).is_err());
    assert!(db.get_shares(doc.id).unwrap()[0].last_accessed_at.is_none());
    db.resolve_share(&share.token, Some(guest.id)).unwrap();
    assert!(db.get_shares(doc.id).unwrap()[0].last_accessed_at.is_some());
    let expired = db
        .create_share(
            doc.id,
            owner.id,
            Some(guest.id),
            SharePermission::Edit,
            Some(chrono::Utc::now() - chrono::Duration::seconds(1)),
        )
        .unwrap();
    assert!(db.resolve_share(&expired.token, Some(guest.id)).is_err());
    let update = UpdateDocumentRequest {
        base_revision: Some(1),
        title: Some("denied".into()),
        svg_content: None,
    };
    assert_eq!(
        db.update_document(doc.id, guest.id, &update)
            .unwrap_err()
            .status,
        404
    );
    assert_eq!(
        db.get_document(doc.id, owner.id).unwrap().unwrap().revision,
        1
    );
}

#[test]
fn independent_connections_commit_one_revision_and_recover_all_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("drawings.sqlite");
    let db = Store::open(&path).unwrap();
    let user = db
        .get_or_create_oauth_user("test", "account", "first@example.org", "first", "hash")
        .unwrap();
    let doc = db.create_document(user.id, "original", "<svg/>").unwrap();
    let share = db
        .create_share(doc.id, user.id, None, SharePermission::View, None)
        .unwrap();
    let asset = AssetStore::from(db.clone())
        .upload_asset(user.id, "a.png", "image/png", vec![1, 2, 3])
        .unwrap();
    PreferencesStore::from(db.clone())
        .merge(user.id, json!({"theme":"custom"}))
        .unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let workers: Vec<_> = ["first", "second"]
        .into_iter()
        .map(|content| {
            let worker = Store::open(&path).unwrap();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                worker.update_document(
                    doc.id,
                    user.id,
                    &UpdateDocumentRequest {
                        base_revision: Some(1),
                        title: None,
                        svg_content: Some(content.to_string()),
                    },
                )
            })
        })
        .collect();
    let results: Vec<_> = workers
        .into_iter()
        .map(|task| task.join().unwrap())
        .collect();
    let winner = results
        .iter()
        .find_map(|result| result.as_ref().ok())
        .unwrap();
    assert_eq!(
        results
            .iter()
            .filter(|result| result.as_ref().is_err_and(|error| error.status == 409))
            .count(),
        1
    );
    drop(db);

    let reopened = Store::open(&path).unwrap();
    assert_eq!(
        reopened
            .find_user_by_oauth_identity("test", "account")
            .unwrap()
            .unwrap()
            .id,
        user.id
    );
    let (link, current) = reopened.resolve_share(&share.token, None).unwrap();
    assert_eq!(link.id, share.id);
    assert_eq!(current.revision, 2);
    assert_eq!(current.svg_content, winner.svg_content);
    assert_eq!(
        reopened
            .get_version(doc.id, user.id, 2)
            .unwrap()
            .svg_content,
        current.svg_content
    );
    assert_eq!(
        reopened
            .list_versions(doc.id, user.id, 50, 0, false)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        AssetStore::from(reopened.clone())
            .download_asset(asset.id, user.id)
            .unwrap()
            .unwrap()
            .data,
        vec![1, 2, 3]
    );
    assert_eq!(
        PreferencesStore::from(reopened.clone())
            .get(user.id)
            .unwrap()
            .unwrap()
            .theme,
        "custom"
    );

    let backup = dir.path().join("backup.sqlite");
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute("VACUUM INTO ?1", [backup.to_str().unwrap()])
        .unwrap();
    reopened.delete_document(doc.id, user.id).unwrap();
    assert!(reopened.resolve_share(&share.token, None).is_err());
    assert!(reopened.get_version(doc.id, user.id, 2).is_err());
    let restored = Store::open(backup).unwrap();
    assert_eq!(
        restored
            .resolve_share(&share.token, None)
            .unwrap()
            .1
            .svg_content,
        current.svg_content
    );
}

#[tokio::test]
async fn revisions_summaries_and_share_permissions_through_http() {
    let db = Store::new();
    let config = ServerConfig::default();
    let owner = db
        .create_user("owner@example.org", "owner", "hash")
        .unwrap();
    let editor = db
        .create_user("editor@example.org", "editor", "hash")
        .unwrap();
    let viewer = db
        .create_user("viewer@example.org", "viewer", "hash")
        .unwrap();
    let bearer = |id| {
        format!(
            "Bearer {}",
            sivgo_web::auth::create_token(id, &config.jwt_secret)
        )
    };
    let owner_auth = bearer(owner.id);
    let editor_auth = bearer(editor.id);
    let viewer_auth = bearer(viewer.id);
    let doc = db.create_document(owner.id, "first", "<svg/>").unwrap();
    db.create_document(owner.id, "second", "<svg/>").unwrap();
    let service = create_router(db.clone(), &config);
    let list = "http://localhost/api/v1/documents";
    let url = format!("{list}/{}", doc.id);
    let get = |url: String, auth: &str| {
        TestClient::get(url).add_header("authorization", auth.to_string(), true)
    };
    let put = |auth: &str, body: Value| {
        TestClient::put(&url)
            .add_header("authorization", auth.to_owned(), true)
            .json(&body)
    };
    let read = |auth: &str| get(url.clone(), auth);
    let mut response = read(&owner_auth).send(&service).await;
    assert_eq!(response.take_json::<Value>().await.unwrap()["revision"], 1);
    assert_eq!(
        put(&owner_auth, json!({"title":"blind"}))
            .send(&service)
            .await
            .status_code,
        Some(StatusCode::PRECONDITION_REQUIRED)
    );
    let create_share = |recipient: Value, permission: &str| {
        TestClient::post(format!("{url}/shares"))
            .add_header("authorization", owner_auth.clone(), true)
            .json(&json!({"shared_with":recipient,"permission":permission}))
    };
    assert_eq!(
        create_share(Value::Null, "Edit")
            .send(&service)
            .await
            .status_code,
        Some(StatusCode::BAD_REQUEST)
    );
    let mut response = create_share(json!(editor.id), "Edit").send(&service).await;
    assert_eq!(response.status_code, Some(StatusCode::CREATED));
    let share: Value = response.take_json().await.unwrap();
    assert_eq!(
        create_share(json!(viewer.id), "View")
            .send(&service)
            .await
            .status_code,
        Some(StatusCode::CREATED)
    );
    for auth in [&viewer_auth, &editor_auth] {
        assert_eq!(
            read(auth).send(&service).await.status_code,
            Some(StatusCode::OK)
        );
    }
    let link = format!(
        "http://localhost/api/v1/shared/{}",
        share["token"].as_str().unwrap()
    );
    assert_eq!(
        get(link.clone(), &viewer_auth)
            .send(&service)
            .await
            .status_code,
        Some(StatusCode::NOT_FOUND)
    );
    assert_eq!(
        get(link.clone(), &editor_auth)
            .send(&service)
            .await
            .status_code,
        Some(StatusCode::OK)
    );
    let save = json!({"base_revision":1,"svg_content":"<svg><circle/></svg>"});
    assert_eq!(
        put(&viewer_auth, save.clone())
            .send(&service)
            .await
            .status_code,
        Some(StatusCode::NOT_FOUND)
    );
    assert_eq!(
        put(&editor_auth, save.clone())
            .send(&service)
            .await
            .status_code,
        Some(StatusCode::OK)
    );
    assert_eq!(
        put(&owner_auth, save).send(&service).await.status_code,
        Some(StatusCode::CONFLICT)
    );

    let mut res = get(format!("{list}?limit=1&offset=1"), &owner_auth)
        .send(&service)
        .await;
    let page: Vec<Value> = res.take_json().await.unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0]["title"], "second");
    assert!(page[0].get("svg_content").is_none());
    for full in [false, true] {
        let mut res = get(
            format!("{url}/versions?include_content={full}"),
            &owner_auth,
        )
        .send(&service)
        .await;
        let history: Vec<Value> = res.take_json().await.unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[1].get("svg_content").is_some(), full);
    }
    let mut res = get(format!("{url}/versions/2"), &owner_auth)
        .send(&service)
        .await;
    assert_eq!(
        res.take_json::<Value>().await.unwrap()["svg_content"],
        "<svg><circle/></svg>"
    );
    assert_eq!(
        get(format!("{url}/versions/2"), &viewer_auth)
            .send(&service)
            .await
            .status_code,
        Some(StatusCode::NOT_FOUND)
    );
    let revoke = TestClient::delete(format!("{url}/shares/{}", share["id"].as_str().unwrap()))
        .add_header("authorization", owner_auth.clone(), true);
    assert_eq!(
        revoke.send(&service).await.status_code,
        Some(StatusCode::OK)
    );
    assert_eq!(
        get(link, &editor_auth).send(&service).await.status_code,
        Some(StatusCode::NOT_FOUND)
    );
    assert_eq!(
        read(&editor_auth).send(&service).await.status_code,
        Some(StatusCode::NOT_FOUND)
    );
    assert_eq!(
        put(&editor_auth, json!({"base_revision":2,"title":"denied"}))
            .send(&service)
            .await
            .status_code,
        Some(StatusCode::NOT_FOUND)
    );
}
