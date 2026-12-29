//! Pure UI navigation, selection indices, filters, and overlay state for OceanLauncher.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Play,
    Ports,
    Sessions,
    Saves,
    Gallery,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Play,
        Tab::Ports,
        Tab::Sessions,
        Tab::Saves,
        Tab::Gallery,
        Tab::Settings,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Play => "play",
            Self::Ports => "ports",
            Self::Sessions => "sessions",
            Self::Saves => "saves",
            Self::Gallery => "gallery",
            Self::Settings => "settings",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Play => "PLAY",
            Self::Ports => "PORTS",
            Self::Sessions => "SESSIONS",
            Self::Saves => "SAVES",
            Self::Gallery => "GALLERY",
            Self::Settings => "SETTINGS",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Play => 0,
            Self::Ports => 1,
            Self::Sessions => 2,
            Self::Saves => 3,
            Self::Gallery => 4,
            Self::Settings => 5,
        }
    }

    pub fn prev(self) -> Self {
        let n = Self::ALL.len();
        Self::ALL[(self.index() + n - 1) % n]
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn from_number(n: u8) -> Option<Self> {
        match n {
            1 => Some(Self::Play),
            2 => Some(Self::Ports),
            3 => Some(Self::Sessions),
            4 => Some(Self::Saves),
            5 => Some(Self::Gallery),
            6 => Some(Self::Settings),
            _ => None,
        }
    }

    pub fn from_setting(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "play" => Some(Self::Play),
            "ports" => Some(Self::Ports),
            "sessions" | "statistics" => Some(Self::Sessions),
            "saves" => Some(Self::Saves),
            "gallery" | "photos" => Some(Self::Gallery),
            "settings" => Some(Self::Settings),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortsFilter {
    All,
    Installed,
    Compatible,
}

impl PortsFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::Installed, Self::Compatible];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Installed => "Installed",
            Self::Compatible => "Ready",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Installed => 1,
            Self::Compatible => 2,
        }
    }

    pub fn step(self, delta: isize) -> Self {
        let n = Self::ALL.len() as isize;
        let next = (self.index() as isize + delta).rem_euclid(n) as usize;
        Self::ALL[next]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortsSort {
    Fit,
    Score,
    Name,
}

impl PortsSort {
    pub const ALL: [Self; 3] = [Self::Fit, Self::Score, Self::Name];

    pub fn label(self) -> &'static str {
        match self {
            Self::Fit => "Best Fit",
            Self::Score => "Progress",
            Self::Name => "Name",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Fit => 0,
            Self::Score => 1,
            Self::Name => 2,
        }
    }

    pub fn step(self, delta: isize) -> Self {
        let n = Self::ALL.len() as isize;
        let next = (self.index() as isize + delta).rem_euclid(n) as usize;
        Self::ALL[next]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    Presets,
    GraphicsIni,
    Runtimes,
    Launcher,
}

impl SettingsSection {
    pub const ALL: [Self; 4] = [
        Self::Presets,
        Self::GraphicsIni,
        Self::Runtimes,
        Self::Launcher,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Presets => 0,
            Self::GraphicsIni => 1,
            Self::Runtimes => 2,
            Self::Launcher => 3,
        }
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavesSection {
    Backups,
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveEditorField {
    Title,
    Cash,
    Checking,
    Savings,
    Health,
    Armor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchFocus {
    Ports,
    OptionEdit(String),
    SaveName,
    SaveEditorField(SaveEditorField),
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub ok: bool,
    pub seq: u64,
}

#[derive(Debug, Clone)]
pub struct ConfirmDialog {
    pub title: String,
    pub body: String,
    pub confirm_label: String,
    pub danger: bool,
    pub action: ConfirmAction,
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    UninstallPort(String),
    DeleteSaveSlot { port_id: String, name: String },
    DeleteSaveAuto { port_id: String, archive: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_round_trip() {
        assert_eq!(Tab::ALL.len(), 6);
        for (idx, tab) in Tab::ALL.iter().enumerate() {
            assert_eq!(tab.index(), idx);
            assert_eq!(Tab::from_number((idx + 1) as u8), Some(*tab));
            assert_eq!(Tab::from_setting(tab.id()), Some(*tab));
        }
        assert_eq!(Tab::Play.prev(), Tab::Settings);
        assert_eq!(Tab::Settings.next(), Tab::Play);
        assert_eq!(PortsFilter::All.step(-1), PortsFilter::Compatible);
        assert_eq!(PortsSort::Name.step(1), PortsSort::Fit);
    }
}
