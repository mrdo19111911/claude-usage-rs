use super::*;
use crate::usage_log::tests::{temp_dir, test_app};

fn names(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(root).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn copies_the_login_and_the_saved_accounts() {
    let d = temp_dir("lb-copy");
    let app = test_app(&d);
    fs::write(&app.creds_file, "{\"claudeAiOauth\":{\"refreshToken\":\"old\"}}").unwrap();
    fs::write(&app.data_file, "{\"accounts\":[]}").unwrap();
    let b = app.backup_cli_login(1_700_000_000_000).unwrap().unwrap();
    assert_eq!(b, d.join(DIR).join("1700000000000"));
    assert_eq!(fs::read_to_string(b.join(CREDS)).unwrap(), "{\"claudeAiOauth\":{\"refreshToken\":\"old\"}}");
    assert_eq!(fs::read_to_string(b.join(STATE)).unwrap(), "{\"accounts\":[]}");
}

#[test]
fn nothing_on_disk_is_no_backup() {
    let d = temp_dir("lb-none");
    let app = test_app(&d);
    assert_eq!(app.backup_cli_login(1).unwrap(), None);
    assert!(!d.join(DIR).exists());
}

#[test]
fn keeps_the_newest_five_and_leaves_other_folders() {
    let d = temp_dir("lb-prune");
    let root = d.join(DIR);
    fs::create_dir_all(root.join("notes")).unwrap();
    for t in 1..=8 {
        save(&root, t * 10, &[(CREDS, format!("{t}"))]).unwrap();
    }
    assert_eq!(names(&root), vec!["40", "50", "60", "70", "80", "notes"]);
}
