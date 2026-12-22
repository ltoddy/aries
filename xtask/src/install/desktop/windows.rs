use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::{env, fs};

use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, IPersistFile,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
};
use windows::core::{HSTRING, Interface};

const INSTALL_DIRECTORY: &str = "Aries Desktop";
const SHORTCUT_NAME: &str = "Aries Desktop.lnk";

pub fn install(workspace_root: impl AsRef<Path>) {
    let workspace_root = workspace_root.as_ref();
    let binary_directory = crate::bundle::desktop::build_release(workspace_root, None);

    let local_app_data =
        env::var("LOCALAPPDATA").expect("LOCALAPPDATA environment variable is not set");
    let install_directory = PathBuf::from(local_app_data).join(INSTALL_DIRECTORY);
    fs::create_dir_all(&install_directory).expect("failed to create install directory");

    copy_binary(
        binary_directory.join("aries-desktop.exe"),
        install_directory.join("aries-desktop.exe"),
    );
    copy_binary(binary_directory.join("aries.exe"), install_directory.join("aries.exe"));

    let installed_executable = install_directory.join("aries-desktop.exe");
    let desktop_directory = known_desktop_directory();
    let shortcut_path = desktop_directory.join(SHORTCUT_NAME);

    create_shortcut(&installed_executable, &install_directory, &shortcut_path);

    println!("Installed: {}", installed_executable.display());
    println!("Shortcut: {}", shortcut_path.display());
}

fn copy_binary(source: impl AsRef<Path>, destination: impl AsRef<Path>) {
    let source = source.as_ref();
    let destination = destination.as_ref();
    fs::copy(source, destination)
        .unwrap_or_else(|error| panic!("failed to copy `{}`: {error}", source.display()));
}

fn known_desktop_directory() -> PathBuf {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)
            .expect("SHGetKnownFolderPath(FOLDERID_Desktop) failed");
        let directory = path.to_string().expect("desktop path is not valid UTF-16");
        CoTaskMemFree(Some(path.as_ptr() as *const c_void));
        PathBuf::from(directory)
    }
}

fn create_shortcut(
    target: impl AsRef<Path>,
    working_directory: impl AsRef<Path>,
    shortcut_path: impl AsRef<Path>,
) {
    let target = target.as_ref();
    let working_directory = working_directory.as_ref();
    let shortcut_path = shortcut_path.as_ref();
    unsafe {
        let init_result = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let init_succeeded = init_result.is_ok() || init_result == RPC_E_CHANGED_MODE;
        let message = format!("CoInitializeEx failed: {init_result}");
        init_succeeded.then_some(()).expect(message.as_str());

        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .expect("CoCreateInstance(ShellLink) failed");

        let target_path = HSTRING::from(target.as_os_str());
        link.SetPath(&target_path).expect("IShellLinkW::SetPath failed");

        let working_directory = HSTRING::from(working_directory.as_os_str());
        link.SetWorkingDirectory(&working_directory)
            .expect("IShellLinkW::SetWorkingDirectory failed");

        let icon_location = HSTRING::from(format!("{},0", target.display()));
        link.SetIconLocation(&icon_location, 0).expect("IShellLinkW::SetIconLocation failed");

        let persist: IPersistFile = link.cast().expect("failed to query IPersistFile");
        let shortcut = HSTRING::from(shortcut_path.as_os_str());
        persist.Save(&shortcut, true).expect("IPersistFile::Save failed");
    }
}
