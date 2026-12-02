//! Plan the entire batch before publishing any SVG into the chosen folder.
use rfd::{MessageButtons, MessageDialog, MessageDialogResult};
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

struct Page {
    path: PathBuf,
    svg: String,
    exists: bool,
}

fn existing_file(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err(io::Error::other(format!(
            "{} is not a regular file",
            path.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn plan(pages: Vec<(String, String)>, folder: &Path) -> io::Result<Vec<Page>> {
    if pages.is_empty() {
        return Err(io::Error::other("The drawing has no pages to export"));
    }
    pages
        .into_iter()
        .enumerate()
        .map(|(index, (label, svg))| {
            let number = index + 1;
            let stem = super::safe_page_file_stem(&label, number);
            let path = folder.join(format!("{number:03}_{stem}.svg"));
            Ok(Page {
                exists: existing_file(&path)?,
                path,
                svg,
            })
        })
        .collect()
}

fn keep_both(pages: &mut [Page]) -> io::Result<()> {
    for page in pages.iter_mut().filter(|page| page.exists) {
        let stem = page
            .path
            .file_stem()
            .expect("planned SVG filename")
            .to_string_lossy();
        for number in 2_u64.. {
            let candidate = page.path.with_file_name(format!("{stem} ({number}).svg"));
            if !candidate.try_exists()? {
                page.path = candidate;
                page.exists = false;
                break;
            }
        }
    }
    Ok(())
}

fn publish(pages: &[Page], folder: &Path) -> io::Result<()> {
    let staging = tempfile::tempdir_in(folder)?;
    let mut prepared = Vec::with_capacity(pages.len());
    for page in pages {
        let mut file = tempfile::NamedTempFile::new_in(staging.path())?;
        file.write_all(page.svg.as_bytes())?;
        file.as_file().sync_all()?;
        prepared.push(file);
    }
    let mut installed = Vec::new();
    let mut backups = Vec::new();
    let result = (|| -> io::Result<()> {
        for (index, (page, file)) in pages.iter().zip(prepared).enumerate() {
            if page.exists && existing_file(&page.path)? {
                let backup = staging.path().join(format!("original-{index}"));
                fs::rename(&page.path, &backup)?;
                backups.push((backup, &page.path));
            }
            file.persist_noclobber(&page.path)
                .map_err(|error| error.error)?;
            installed.push(&page.path);
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut restore_failed = false;
        for path in installed.into_iter().rev() {
            restore_failed |= fs::remove_file(path).is_err();
        }
        for (backup, path) in backups.into_iter().rev() {
            restore_failed |= fs::rename(backup, path).is_err();
        }
        if restore_failed {
            return Err(io::Error::other(format!(
                "{error}. Some files could not be restored. Backups are in {}",
                staging.keep().display()
            )));
        }
        return Err(error);
    }
    Ok(())
}

pub(super) fn show(pages: Vec<(String, String)>, folder: &Path) {
    let export = || -> io::Result<()> {
        let mut pages = plan(pages, folder)?;
        let conflicts: Vec<_> = pages
            .iter()
            .filter(|page| page.exists)
            .map(|page| page.path.file_name().unwrap_or_default().to_string_lossy())
            .collect();
        if !conflicts.is_empty() {
            let choice = MessageDialog::new()
                .set_title("Page export conflicts")
                .set_description(format!(
                    "These files already exist:\n{}",
                    conflicts.join("\n")
                ))
                .set_buttons(MessageButtons::YesNoCancelCustom(
                    "Replace".into(),
                    "Keep both".into(),
                    "Cancel".into(),
                ))
                .show();
            match choice {
                MessageDialogResult::Yes => {}
                MessageDialogResult::Custom(label) if label == "Replace" => {}
                MessageDialogResult::No => keep_both(&mut pages)?,
                MessageDialogResult::Custom(label) if label == "Keep both" => {
                    keep_both(&mut pages)?
                }
                _ => return Ok(()),
            }
        }
        publish(&pages, folder)?;
        MessageDialog::new()
            .set_title("Pages exported")
            .set_description(format!(
                "Wrote {} SVG page(s) to {}",
                pages.len(),
                folder.display()
            ))
            .show();
        Ok(())
    };
    if let Err(error) = export() {
        super::report_error("Could not export SVG pages", &error.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflicts_are_checked_before_any_publishing_and_a_late_conflict_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("001_A.svg");
        let second = dir.path().join("002_B.svg");
        let pages = || vec![("A".into(), "new A".into()), ("B".into(), "new B".into())];
        fs::write(&first, "original").unwrap();
        fs::create_dir(&second).unwrap();
        assert!(plan(pages(), dir.path()).is_err());
        fs::remove_dir(&second).unwrap();
        let batch = plan(pages(), dir.path()).unwrap();
        fs::write(&second, "late").unwrap();
        assert!(publish(&batch, dir.path()).is_err());
        assert_eq!(fs::read_to_string(&first).unwrap(), "original");
        assert_eq!(fs::read_to_string(&second).unwrap(), "late");

        let mut batch = plan(pages(), dir.path()).unwrap();
        keep_both(&mut batch).unwrap();
        publish(&batch, dir.path()).unwrap();
        assert_eq!(fs::read_to_string(&batch[0].path).unwrap(), "new A");
        assert_eq!(fs::read_to_string(first).unwrap(), "original");
    }
}
