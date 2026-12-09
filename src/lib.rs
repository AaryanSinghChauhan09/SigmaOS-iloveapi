#![forbid(unsafe_code)]
//! iLoveAPI client library
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ComponentStatus {
    Active,
    Inactive,
    Error(String),
}

#[derive(Debug, Error)]
pub enum ComponentError {
    #[error("component not found: {0}")]
    NotFound(String),
    #[error("invalid component id: {0}")]
    InvalidId(String),
    #[error("duplicate component: {0}")]
    Duplicate(String),
}

pub struct ComponentRegistry {
    components: Vec<Component>,
}

impl ComponentRegistry {
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
        }
    }

    pub fn register(
        &mut self,
        id: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<(), ComponentError> {
        let id = id.into();
        if id.is_empty() {
            return Err(ComponentError::InvalidId(id));
        }
        if self.components.iter().any(|c| c.id == id) {
            return Err(ComponentError::Duplicate(id));
        }
        self.components.push(Component {
            id,
            name: name.into(),
            enabled: true,
            status: ComponentStatus::Inactive,
        });
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }

    pub fn activate(&mut self, id: &str) -> Result<(), ComponentError> {
        self.components
            .iter_mut()
            .find(|c| c.id == id)
            .map(|c| c.status = ComponentStatus::Active)
            .ok_or_else(|| ComponentError::NotFound(id.to_string()))
    }

    pub fn list(&self) -> &[Component] {
        &self.components
    }
}

impl Default for ComponentRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ---------- iloveapi integration probe ----------

use std::path::PathBuf;

/// Candidate binaries that provide the wrapped application/tool.
pub const PROBE_BINARIES: &[&str] = &["iloveapi"];

/// pkg-config modules to probe (GUI frameworks/libs).
pub const PROBE_PKGCONFIG: &[&str] = &[];

/// .desktop file stems to look for under XDG data dirs.
pub const PROBE_DESKTOP: &[&str] = &[];

fn which(prog: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|d| d.join(prog))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            ["/usr/bin", "/usr/local/bin", "/bin", "/snap/bin"]
                .iter()
                .map(|d| PathBuf::from(d).join(prog))
                .find(|p| p.is_file())
        })
}

/// First probe binary found on the system.
pub fn detected_binary() -> Option<(&'static str, PathBuf)> {
    PROBE_BINARIES
        .iter()
        .find_map(|b| which(b).map(|p| (*b, p)))
}

/// Whether any pkg-config module resolves.
pub fn detected_pkgconfig() -> Vec<&'static str> {
    PROBE_PKGCONFIG
        .iter()
        .filter(|m| {
            std::process::Command::new("pkg-config")
                .args(["--exists", m])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        })
        .copied()
        .collect()
}

/// .desktop files matching probe stems.
pub fn detected_desktop() -> Vec<PathBuf> {
    let mut roots = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".local/share/applications"));
    }
    let mut out = Vec::new();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let stem = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if PROBE_DESKTOP
                .iter()
                .any(|d| stem == *d || stem.starts_with(&format!("{d}-")))
            {
                out.push(p);
            }
        }
    }
    out
}

/// Run `<bin> --version` with a hard timeout; return first line.
pub fn detect_version() -> Option<String> {
    let (_, path) = detected_binary()?;
    let out = std::process::Command::new("timeout")
        .args(["2", path.to_str()?, "--version"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .next()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
}

/// Human-readable integration status.
pub fn status_report() -> String {
    let bin = detected_binary().map(|(n, _)| n.to_string());
    let pkgs = detected_pkgconfig();
    let desks = detected_desktop();
    let mut parts = Vec::new();
    parts.push(match &bin {
        Some(b) => format!("binary: {b}"),
        None => "binary: not found".to_string(),
    });
    if !pkgs.is_empty() {
        parts.push(format!("pkg-config: {}", pkgs.join(", ")));
    }
    if !desks.is_empty() {
        parts.push(format!("desktop entries: {}", desks.len()));
    }
    if let Some(v) = detect_version() {
        parts.push(format!("version: {v}"));
    }
    parts.join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_get_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        // Act
        reg.register("comp-1", "Component One").unwrap();
        let c = reg.get("comp-1");
        // Assert
        assert!(c.is_some());
        assert_eq!(c.unwrap().name, "Component One");
    }

    #[test]
    fn test_activate_status_lifecycle_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("comp-2", "Component Two").unwrap();
        // Act
        reg.activate("comp-2").unwrap();
        let c = reg.get("comp-2").unwrap();
        // Assert
        assert_eq!(c.status, ComponentStatus::Active);
    }

    #[test]
    fn test_duplicate_registration_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("comp-3", "Component Three").unwrap();
        // Act
        let result = reg.register("comp-3", "Component Three Again");
        // Assert
        assert!(matches!(result, Err(ComponentError::Duplicate(_))));
    }

    #[test]
    fn test_invalid_empty_id_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        // Act
        let result = reg.register("", "Empty");
        // Assert
        assert!(matches!(result, Err(ComponentError::InvalidId(_))));
    }

    #[test]
    fn test_activate_not_found() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        // Act
        let result = reg.activate("nonexistent");
        // Assert
        assert!(matches!(result, Err(ComponentError::NotFound(_))));
    }

    #[test]
    fn test_get_nonexistent() {
        // Arrange
        let reg = ComponentRegistry::new();
        // Act / Assert
        assert!(reg.get("nonexistent").is_none());
    }

    #[test]
    fn test_list_components() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("item-1", "First Item").unwrap();
        reg.register("item-2", "Second Item").unwrap();
        // Act / Assert
        assert_eq!(reg.list().len(), 2);
    }

    #[test]
    fn test_component_default_enabled() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("item", "Item").unwrap();
        // Act / Assert
        assert!(reg.get("item").unwrap().enabled);
    }

    #[test]
    fn test_initial_status_inactive() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("item", "Item").unwrap();
        // Act / Assert
        assert_eq!(reg.get("item").unwrap().status, ComponentStatus::Inactive);
    }
}
