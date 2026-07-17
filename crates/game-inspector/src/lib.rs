use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const GAME_ASSEMBLY: &str = "GameAssembly.dll";
const UNITY_PLAYER: &str = "UnityPlayer.dll";
const GLOBAL_METADATA: &str = "il2cpp_data/Metadata/global-metadata.dat";
const BOOT_CONFIG: &str = "boot.config";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectionClassification {
    ConfirmedUnityIl2Cpp,
    PossibleUnity,
    NotDetected,
    InvalidPath,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDirectoryFinding {
    pub name: OsString,
    pub global_metadata_found: bool,
    pub boot_config_found: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectionReport {
    pub inspection_path: PathBuf,
    pub classification: InspectionClassification,
    pub game_assembly_found: bool,
    pub unity_player_found: bool,
    pub data_directories: Vec<DataDirectoryFinding>,
    pub global_metadata_found: bool,
    pub boot_config_found: bool,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

pub fn inspect_game_directory(path: &Path) -> InspectionReport {
    let inspection_path = path.to_path_buf();
    let root_metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return invalid_report(inspection_path, "The inspection path does not exist.");
        }
        Err(error) => {
            return invalid_report(
                inspection_path,
                format!("Unable to inspect the path: {error}"),
            );
        }
    };

    if !root_metadata.is_dir() {
        return invalid_report(inspection_path, "The inspection path is not a directory.");
    }

    let game_assembly_found = match is_file(&path.join(GAME_ASSEMBLY)) {
        Ok(found) => found,
        Err(error) => {
            return invalid_report(
                inspection_path,
                format!("Unable to inspect {GAME_ASSEMBLY}: {error}"),
            );
        }
    };
    let unity_player_found = match is_file(&path.join(UNITY_PLAYER)) {
        Ok(found) => found,
        Err(error) => {
            return invalid_report(
                inspection_path,
                format!("Unable to inspect {UNITY_PLAYER}: {error}"),
            );
        }
    };

    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) => {
            return invalid_report(
                inspection_path,
                format!("Unable to read the inspection directory: {error}"),
            );
        }
    };

    let mut data_directories = Vec::new();
    for entry_result in entries {
        let entry = match entry_result {
            Ok(entry) => entry,
            Err(error) => {
                return invalid_report(
                    inspection_path,
                    format!("Unable to read a directory entry: {error}"),
                );
            }
        };
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                return invalid_report(
                    inspection_path,
                    format!("Unable to inspect a directory entry: {error}"),
                );
            }
        };
        if !file_type.is_dir() {
            continue;
        }

        let name = entry.file_name();
        if !name.to_string_lossy().ends_with("_Data") {
            continue;
        }

        let data_path = entry.path();
        let global_metadata_found = match is_file(&data_path.join(GLOBAL_METADATA)) {
            Ok(found) => found,
            Err(error) => {
                return invalid_report(
                    inspection_path,
                    format!(
                        "Unable to inspect global-metadata.dat in {}: {error}",
                        name.to_string_lossy()
                    ),
                );
            }
        };
        let boot_config_found = match is_file(&data_path.join(BOOT_CONFIG)) {
            Ok(found) => found,
            Err(error) => {
                return invalid_report(
                    inspection_path,
                    format!(
                        "Unable to inspect boot.config in {}: {error}",
                        name.to_string_lossy()
                    ),
                );
            }
        };

        data_directories.push(DataDirectoryFinding {
            name,
            global_metadata_found,
            boot_config_found,
        });
    }

    data_directories.sort_by(|left, right| left.name.cmp(&right.name));
    let global_metadata_found = data_directories
        .iter()
        .any(|finding| finding.global_metadata_found);
    let boot_config_found = data_directories
        .iter()
        .any(|finding| finding.boot_config_found);
    let has_data_directory = !data_directories.is_empty();

    let classification =
        if game_assembly_found && unity_player_found && has_data_directory && global_metadata_found
        {
            InspectionClassification::ConfirmedUnityIl2Cpp
        } else if unity_player_found && has_data_directory {
            InspectionClassification::PossibleUnity
        } else {
            InspectionClassification::NotDetected
        };

    let mut warnings = Vec::new();
    if !game_assembly_found {
        warnings.push(format!("{GAME_ASSEMBLY} was not found."));
    }
    if !unity_player_found {
        warnings.push(format!("{UNITY_PLAYER} was not found."));
    }
    if !has_data_directory {
        warnings.push("No directory ending in _Data was found.".to_owned());
    } else if !global_metadata_found {
        warnings.push("No _Data directory contains global-metadata.dat.".to_owned());
    }

    InspectionReport {
        inspection_path,
        classification,
        game_assembly_found,
        unity_player_found,
        data_directories,
        global_metadata_found,
        boot_config_found,
        warnings,
        errors: Vec::new(),
    }
}

fn is_file(path: &Path) -> io::Result<bool> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn invalid_report(inspection_path: PathBuf, error: impl Into<String>) -> InspectionReport {
    InspectionReport {
        inspection_path,
        classification: InspectionClassification::InvalidPath,
        game_assembly_found: false,
        unity_player_found: false,
        data_directories: Vec::new(),
        global_metadata_found: false,
        boot_config_found: false,
        warnings: Vec::new(),
        errors: vec![error.into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory {
        path: PathBuf,
    }

    impl TestDirectory {
        fn new(label: &str) -> Self {
            let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "game-localizer-inspector-{label}-{}-{id}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create unique test directory");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create fixture parent directories");
        }
        File::create(path).expect("create empty fixture file");
    }

    fn add_root_markers(root: &Path) {
        touch(&root.join(GAME_ASSEMBLY));
        touch(&root.join(UNITY_PLAYER));
    }

    fn add_valid_data_directory(root: &Path, name: &str) {
        let data = root.join(name);
        touch(&data.join(GLOBAL_METADATA));
        touch(&data.join(BOOT_CONFIG));
    }

    #[test]
    fn confirms_complete_il2cpp_directory() {
        let fixture = TestDirectory::new("complete");
        add_root_markers(fixture.path());
        add_valid_data_directory(fixture.path(), "Sample_Data");

        let report = inspect_game_directory(fixture.path());

        assert_eq!(
            report.classification,
            InspectionClassification::ConfirmedUnityIl2Cpp
        );
        assert!(report.global_metadata_found);
        assert!(report.boot_config_found);
    }

    #[test]
    fn missing_metadata_is_not_confirmed() {
        let fixture = TestDirectory::new("missing-metadata");
        add_root_markers(fixture.path());
        fs::create_dir_all(fixture.path().join("Sample_Data")).expect("create _Data directory");

        let report = inspect_game_directory(fixture.path());

        assert_eq!(
            report.classification,
            InspectionClassification::PossibleUnity
        );
        assert!(!report.global_metadata_found);
    }

    #[test]
    fn empty_directory_is_not_detected() {
        let fixture = TestDirectory::new("empty");

        let report = inspect_game_directory(fixture.path());

        assert_eq!(report.classification, InspectionClassification::NotDetected);
    }

    #[test]
    fn missing_path_is_invalid() {
        let fixture = TestDirectory::new("missing-path-parent");
        let missing = fixture.path().join("does-not-exist");

        let report = inspect_game_directory(&missing);

        assert_eq!(report.classification, InspectionClassification::InvalidPath);
        assert!(!report.errors.is_empty());
    }

    #[test]
    fn finds_valid_directory_among_multiple_data_directories() {
        let fixture = TestDirectory::new("multiple-data");
        add_root_markers(fixture.path());
        fs::create_dir_all(fixture.path().join("Broken_Data"))
            .expect("create incomplete _Data directory");
        add_valid_data_directory(fixture.path(), "Working_Data");

        let report = inspect_game_directory(fixture.path());

        assert_eq!(
            report.classification,
            InspectionClassification::ConfirmedUnityIl2Cpp
        );
        assert_eq!(report.data_directories.len(), 2);
    }

    #[test]
    fn supports_spaces_and_non_ascii_paths() {
        let fixture = TestDirectory::new("带 空格");
        add_root_markers(fixture.path());
        add_valid_data_directory(fixture.path(), "示例 游戏_Data");

        let report = inspect_game_directory(fixture.path());

        assert_eq!(
            report.classification,
            InspectionClassification::ConfirmedUnityIl2Cpp
        );
    }

    #[test]
    fn regular_file_path_is_invalid() {
        let fixture = TestDirectory::new("regular-file");
        let file = fixture.path().join("not-a-directory");
        touch(&file);

        let report = inspect_game_directory(&file);

        assert_eq!(report.classification, InspectionClassification::InvalidPath);
    }

    #[test]
    fn malformed_data_structure_does_not_panic_or_confirm() {
        let fixture = TestDirectory::new("malformed");
        add_root_markers(fixture.path());
        touch(&fixture.path().join("NotADirectory_Data"));
        let metadata_as_directory = fixture.path().join("Malformed_Data").join(GLOBAL_METADATA);
        fs::create_dir_all(metadata_as_directory).expect("create malformed metadata directory");

        let report = inspect_game_directory(fixture.path());

        assert_eq!(
            report.classification,
            InspectionClassification::PossibleUnity
        );
        assert!(!report.global_metadata_found);
    }
}
