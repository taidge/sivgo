//! The desktop's application-wide widget appearance, resolved on the UI thread.
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EditorAppearance {
    pub light: bool,
    pub tool_icon_size: u8,
}

thread_local! {
    static CURRENT: Cell<EditorAppearance> = const {
        Cell::new(EditorAppearance { light: false, tool_icon_size: 24 })
    };
}

impl EditorAppearance {
    pub fn resolve(theme: &str, icon_size: &str, system_light: bool) -> Self {
        Self {
            light: theme == "Light" || (theme == "System" && system_light),
            tool_icon_size: match icon_size {
                "Small" => 16,
                "Large" => 32,
                _ => 24,
            },
        }
    }

    pub fn activate(self) {
        CURRENT.set(self);
    }

    pub fn current() -> Self {
        CURRENT.get()
    }

    pub fn theme(self) -> sapid::Theme {
        if self.light {
            sapid::Theme::light()
        } else {
            sapid::Theme::dark()
        }
    }
}

pub fn editor_theme() -> sapid::Theme {
    EditorAppearance::current().theme()
}
