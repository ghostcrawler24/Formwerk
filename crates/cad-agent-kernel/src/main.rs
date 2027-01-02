use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use project_kernel::{
    ChangeEntry, ParameterState, ValidationSeverity, load_project, summarize_project_change,
    validate_project_path,
};

fn main() -> ExitCode {
    let mut args = env::args_os();
    let program_name = args
        .next()
        .unwrap_or_else(|| OsString::from("cad-agent-kernel"));
    let Some(command) = args.next() else {
        print_usage(&program_name);
        return ExitCode::from(2);
    };

    match command.to_str() {
        Some("validate") => run_validate(args, &program_name),
        Some("summarize") => run_summarize(args, &program_name),
        _ => {
            print_usage(&program_name);
            ExitCode::from(2)
        }
    }
}

fn run_summarize(mut args: env::ArgsOs, program_name: &OsString) -> ExitCode {
    let Some(before_path) = args.next() else {
        print_usage(program_name);
        return ExitCode::from(2);
    };
    let Some(after_path) = args.next() else {
        print_usage(program_name);
        return ExitCode::from(2);
    };

    if args.next().is_some() {
        print_usage(program_name);
        return ExitCode::from(2);
    }

    let before = match load_project(&before_path) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            eprintln!("Change summary could not run: {error}");
            return ExitCode::from(2);
        }
    };
    let after = match load_project(&after_path) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            eprintln!("Change summary could not run: {error}");
            return ExitCode::from(2);
        }
    };

    let summary = summarize_project_change(&before, &after).folded();
    println!("Change Summary");
    for entry in summary.entries() {
        print_change_entry(entry);
    }

    ExitCode::SUCCESS
}

fn run_validate(mut args: env::ArgsOs, program_name: &OsString) -> ExitCode {
    let Some(project_path) = args.next() else {
        print_usage(program_name);
        return ExitCode::from(2);
    };

    if args.next().is_some() {
        print_usage(program_name);
        return ExitCode::from(2);
    }

    match validate_project_path(&project_path) {
        Ok(report) if report.is_success() => {
            let warnings = report
                .diagnostics()
                .iter()
                .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Warning)
                .collect::<Vec<_>>();

            if warnings.is_empty() {
                println!("Validation succeeded.");
            } else {
                println!("Validation succeeded with warnings.");
                for diagnostic in warnings {
                    match diagnostic.path() {
                        Some(path) => {
                            println!(
                                "{}: warning: {}",
                                path.display(),
                                diagnostic_message(diagnostic)
                            )
                        }
                        None => println!("warning: {}", diagnostic_message(diagnostic)),
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Ok(report) => {
            eprintln!("Validation failed.");
            for diagnostic in report.diagnostics() {
                match diagnostic.path() {
                    Some(path) => eprintln!(
                        "{}: {}{}",
                        path.display(),
                        diagnostic_prefix(diagnostic.severity()),
                        diagnostic_message(diagnostic)
                    ),
                    None => eprintln!(
                        "{}{}",
                        diagnostic_prefix(diagnostic.severity()),
                        diagnostic_message(diagnostic)
                    ),
                }
            }
            ExitCode::from(1)
        }
        Err(error) => {
            eprintln!("Validation could not run: {error}");
            ExitCode::from(2)
        }
    }
}

fn print_change_entry(entry: &ChangeEntry) {
    println!("- {}", entry.summary());
    println!("  status: {}", validation_status_label(entry));
    for warning in entry.warning_references() {
        println!(
            "  warning: {}: {}",
            warning.record_path().display(),
            warning.message()
        );
    }
    for change in entry.parameter_changes() {
        println!(
            "  parameter: {}: {} -> {}",
            change.path(),
            parameter_state_label(change.before()),
            parameter_state_label(change.after())
        );
    }
    println!(
        "  records: {} -> {}",
        record_path_label(entry.record_paths().before()),
        record_path_label(entry.record_paths().after())
    );
}

fn validation_status_label(entry: &ChangeEntry) -> &'static str {
    match entry.validation_status() {
        project_kernel::ValidationStatus::Valid => "valid",
        project_kernel::ValidationStatus::Invalid => "invalid",
    }
}

/// A parameter value as compact JSON, `<missing>` for a field that is not there.
fn parameter_state_label(state: &ParameterState) -> String {
    match state {
        ParameterState::Missing => "<missing>".to_string(),
        ParameterState::Set(value) => value.to_string(),
    }
}

fn record_path_label(path: Option<&Path>) -> String {
    path.map(|path| path.display().to_string())
        .unwrap_or_else(|| "<none>".to_string())
}

fn diagnostic_prefix(severity: ValidationSeverity) -> &'static str {
    match severity {
        ValidationSeverity::Error => "error: ",
        ValidationSeverity::Warning => "warning: ",
    }
}

fn diagnostic_message(diagnostic: &project_kernel::ValidationDiagnostic) -> String {
    diagnostic
        .project_entity_id()
        .map(|entity_id| format!("Project Entity {entity_id}: {}", diagnostic.message()))
        .unwrap_or_else(|| diagnostic.message().to_string())
}

fn print_usage(program_name: &OsString) {
    eprintln!(
        "Usage: {} validate <project-path>\n       {} summarize <before-project-path> <after-project-path>",
        program_name.to_string_lossy(),
        program_name.to_string_lossy()
    );
}
