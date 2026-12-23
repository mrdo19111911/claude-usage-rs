// An all-users copy is not updated without a click, a setup that did not install leaves
// the update on offer, and the update folder is emptied (docs/specs/update.md, "Install").

use super::setup::*;
use super::*;

fn dirs() -> Vec<PathBuf> {
    vec![Path::new("c").join("Program Files"), Path::new("c").join("Program Files (x86)")]
}

#[test]
fn an_exe_under_a_program_folder_needs_admin() {
    let pf = Path::new("c").join("Program Files");
    assert!(needs_admin(&pf.join("SCAS").join("scas.exe"), &dirs()));
    assert!(needs_admin(&Path::new("C").join("PROGRAM FILES (X86)").join("scas").join("SCAS.EXE"), &dirs()), "any case");
    assert!(needs_admin(&pf.join("scas.exe"), &dirs()), "directly in it");
}

#[test]
fn an_exe_elsewhere_does_not_need_admin() {
    let user = Path::new("c").join("Users").join("me").join("AppData").join("Local").join("Programs");
    assert!(!needs_admin(&user.join("SCAS").join("scas.exe"), &dirs()), "a per-user install");
    assert!(!needs_admin(&Path::new("c").join("Program Files Old").join("SCAS").join("scas.exe"), &dirs()), "whole parts, not a text prefix");
    assert!(!needs_admin(&Path::new("c").join("Program Files"), &dirs()), "the folder itself");
    assert!(!needs_admin(&Path::new("d").join("Program Files").join("scas.exe"), &dirs()), "another drive");
    assert!(!needs_admin(&Path::new("c").join("Program Files").join("scas.exe"), &[]), "no folders known");
    assert!(!needs_admin(Path::new("scas.exe"), &[PathBuf::new()]), "an empty folder matches nothing");
}

#[cfg(windows)]
#[test]
fn windows_paths_compare_by_parts() {
    let dirs = [PathBuf::from(r"C:\Program Files\"), PathBuf::from(r"C:\Program Files (x86)")];
    assert!(needs_admin(Path::new(r"c:\program files\SCAS\scas.exe"), &dirs));
    assert!(needs_admin(Path::new(r"C:/Program Files (x86)/SCAS/scas.exe"), &dirs));
    assert!(!needs_admin(Path::new(r"C:\Users\me\AppData\Local\Programs\SCAS\scas.exe"), &dirs));
}

#[test]
fn only_a_copy_that_needs_no_admin_installs_by_itself() {
    let pf = Path::new("c").join("Program Files");
    let (all, me) = (pf.join("SCAS").join("scas.exe"), Path::new("c").join("Users").join("me").join("scas.exe"));
    assert!(installs_by_itself(true, Some(&me), &dirs()), "per-user: silently, as before");
    assert!(!installs_by_itself(true, Some(&all), &dirs()), "all users: no UAC prompt out of nowhere");
    assert!(!installs_by_itself(false, Some(&me), &dirs()), "a build that installs nothing");
    assert!(installs_by_itself(true, None, &dirs()), "exe unknown: as before");
    assert!(!waits_to_install(true, true, installs_by_itself(true, Some(&all), &dirs())), "all users: the 3 days start, the user clicks");
}

#[test]
fn only_exit_code_0_is_an_install() {
    assert_eq!(setup_result(Ok(Some(0))), Ok(()));
    for failed in [Ok(Some(1)), Ok(Some(2)), Ok(Some(5)), Ok(Some(-1)), Ok(None), Err("Access is denied. (os error 5)".to_string())] {
        assert_eq!(setup_result(failed.clone()), Err(NOT_INSTALLED.to_string()), "{failed:?}");
    }
    assert_eq!(NOT_INSTALLED, "The update was not installed. You can try again.");
}

#[test]
fn a_setup_that_did_not_install_leaves_the_update_on_offer() {
    let dir = std::env::temp_dir().join(format!("cud-setup-{}", std::process::id()));
    let a = crate::usage_log::tests::test_app(&dir);
    *a.update.lock().unwrap() = Status { phase: Phase::Installing, latest: Some("999.0.0".into()), ..Default::default() };
    a.install_failed(Phase::Available, NOT_INSTALLED);
    let u = a.update.lock().unwrap().clone();
    assert_eq!(u.phase, Phase::Available, "not stuck on installing");
    assert_eq!(u.error.as_deref(), Some(NOT_INSTALLED));
    assert_eq!(u.latest.as_deref(), Some("999.0.0"));
    drop(u);
    assert!(a.begin_check(), "a new check is not refused");
    a.update.lock().unwrap().phase = Phase::Available;
    if INSTALLS {
        a.begin_install().unwrap();
        assert_eq!(a.update.lock().unwrap().error, None, "a retry clears the message");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_update_folder_is_emptied_of_files_only() {
    let dir = std::env::temp_dir().join(format!("cud-clear-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (upd, sub) = (dir.join("scas-update"), dir.join("scas-update").join("keep"));
    fs::create_dir_all(&sub).unwrap();
    for f in [upd.join("SCAS-Setup-1.0.0.exe"), upd.join("SCAS-Setup-1.1.0.exe.part"), upd.join("setup.log"), sub.join("inner.txt"), dir.join("outside.txt")] {
        fs::write(f, b"x").unwrap();
    }
    clear_dir(&upd);
    let left: Vec<_> = fs::read_dir(&upd).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left, ["keep"], "files gone, a folder below is not touched");
    assert!(sub.join("inner.txt").exists() && dir.join("outside.txt").exists(), "nothing outside the folder");
    clear_dir(&dir.join("missing"));
    let _ = fs::remove_dir_all(&dir);
}
