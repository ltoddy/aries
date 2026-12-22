use std::process::Command;
#[cfg(target_os = "macos")]
use std::process::Output;

fn describe(command: &Command) -> String {
    let mut parts = vec![command.get_program().to_string_lossy().into_owned()];
    parts.extend(command.get_args().map(|arg| arg.to_string_lossy().into_owned()));
    parts.join(" ")
}

pub fn run(command: &mut Command) {
    let description = describe(command);
    let status = command
        .status()
        .unwrap_or_else(|source| panic!("failed to execute `{description}`: {source}"));
    let message = format!("command `{description}` failed with {status}");
    status.success().then_some(()).expect(message.as_str());
}

#[cfg(target_os = "macos")]
pub fn output(command: &mut Command) -> Output {
    let description = describe(command);
    let output = command
        .output()
        .unwrap_or_else(|source| panic!("failed to execute `{description}`: {source}"));
    let message = format!(
        "command `{description}` failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    output.status.success().then_some(()).expect(message.as_str());
    output
}
