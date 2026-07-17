use game_localizer_inspector::{inspect_game_directory, InspectionClassification};
use std::env;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    let first = match arguments.next() {
        Some(argument) => argument,
        None => return argument_error("Expected one game directory path."),
    };

    if first == OsStr::new("--help") || first == OsStr::new("-h") {
        if arguments.next().is_some() {
            return argument_error("--help does not accept additional arguments.");
        }
        print_help();
        return ExitCode::SUCCESS;
    }

    if arguments.next().is_some() {
        return argument_error("Expected exactly one game directory path.");
    }

    let report = inspect_game_directory(&PathBuf::from(first));
    println!("Inspection path: {}", report.inspection_path.display());
    println!("Result: {}", classification_label(report.classification));
    println!();
    println!("Found:");
    print_found(report.game_assembly_found, "GameAssembly.dll");
    print_found(report.unity_player_found, "UnityPlayer.dll");
    if report.data_directories.is_empty() {
        print_found(false, "*_Data directory");
    } else {
        for directory in &report.data_directories {
            print_found(true, &directory.name.to_string_lossy());
        }
    }
    print_found(report.global_metadata_found, "global-metadata.dat");
    print_found(report.boot_config_found, "boot.config (optional)");
    println!();
    println!("Warnings:");
    if report.warnings.is_empty() && report.errors.is_empty() {
        println!("  none");
    } else {
        for error in &report.errors {
            println!("  error: {error}");
        }
        for warning in &report.warnings {
            println!("  {warning}");
        }
    }

    match report.classification {
        InspectionClassification::ConfirmedUnityIl2Cpp => ExitCode::SUCCESS,
        InspectionClassification::InvalidPath => ExitCode::from(2),
        InspectionClassification::PossibleUnity | InspectionClassification::NotDetected => {
            ExitCode::from(1)
        }
    }
}

fn print_help() {
    println!("Read-only Unity IL2CPP game directory inspector");
    println!();
    println!("Usage:");
    println!("  game-localizer-inspector <game-directory>");
    println!("  game-localizer-inspector --help");
    println!();
    println!("The inspector reads directory metadata only and never modifies game files.");
}

fn argument_error(message: &str) -> ExitCode {
    eprintln!("Error: {message}");
    eprintln!("Run with --help for usage information.");
    ExitCode::from(2)
}

fn classification_label(classification: InspectionClassification) -> &'static str {
    match classification {
        InspectionClassification::ConfirmedUnityIl2Cpp => "Confirmed Unity IL2CPP",
        InspectionClassification::PossibleUnity => "Possible Unity",
        InspectionClassification::NotDetected => "Not detected",
        InspectionClassification::InvalidPath => "Invalid path",
    }
}

fn print_found(found: bool, label: &str) {
    let marker = if found { "yes" } else { "no" };
    println!("  [{marker}] {label}");
}
