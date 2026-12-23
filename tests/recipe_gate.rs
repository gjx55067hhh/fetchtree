use fetchtree::gate::check_taskbook;
use fetchtree::recipes::{builtin_recipes, parse_recipe, Library};
use std::fs;

const PA: &str = "site: platform-a\naliases: <PLATFORM>,platform-a.com\n---\n说明行不强制随书。\n- 重载页面，像素程序监测弹窗出现，于其刚出现瞬间在同一坐标连点 3 次\n- 可关弹窗先按配方处置，关不掉才按登录墙停手回报\n";
const GREEN: &str = "# 任务书：<PLATFORM>核查\n## 目标\n浏览器打开<PLATFORM>核查弹窗\n## 站点配方\n重载页面，像素程序监测弹窗出现，于其刚出现瞬间在同一坐标连点 3 次\n可关弹窗先按配方处置，关不掉才按登录墙停手回报\n";
const RED_MISSING: &str = "# 任务书：<PLATFORM>核查\n## 目标\n浏览器打开<PLATFORM>核查弹窗，遇登录墙试一次即停\n## 站点配方\n无在册站点配方。可关弹窗先按配方处置，关不掉才按登录墙停手回报\n";
const RED_PARAPHRASE: &str = "# 任务书：<PLATFORM>核查\n## 目标\n浏览器打开 platform-a.com 核查\n## 站点配方\n弹窗出来多点几次关闭按钮就行。可关弹窗先按配方处置，关不掉才按登录墙停手回报\n";
const GREEN_NOSITE: &str = "# 任务书：本机脚本\n## 目标\n改 hardening 脚本，无站点涉及\n";

fn lib_with(files: &[(&str, &str)]) -> (tempfile_dir::TempDir, Library) {
    let td = tempfile_dir::TempDir::new();
    for (n, c) in files {
        fs::write(td.path().join(n), c).unwrap();
    }
    let lib = Library::load_dir(td.path());
    (td, lib)
}

mod tempfile_dir {
    use std::path::{Path, PathBuf};
    pub struct TempDir(PathBuf);
    impl TempDir {
        pub fn new() -> Self {
            let mut p = std::env::temp_dir();
            let id: u128 = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            p.push(
                format!("fetchtree-test-{id}-{:?}", std::thread::current().id())
                    .replace(['(', ')', ' '], ""),
            );
            std::fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
        pub fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[test]
fn parse_recipe_reads_site_aliases_and_carry_lines() {
    let r = parse_recipe("platform-a.md", PA);
    assert_eq!(r.site, "platform-a");
    assert_eq!(r.aliases, vec!["<PLATFORM>", "platform-a.com"]);
    assert_eq!(r.lines.len(), 2);
    assert!(r.errors.is_empty());
}

#[test]
fn green_verbatim_carry_passes() {
    let (_td, lib) = lib_with(&[("platform-a.md", PA)]);
    assert!(check_taskbook(GREEN, &lib).is_empty());
}

#[test]
fn red_registered_site_claimed_unregistered_fails() {
    let (_td, lib) = lib_with(&[("platform-a.md", PA)]);
    let m = check_taskbook(RED_MISSING, &lib);
    assert!(m.iter().any(|x| x.contains("无在册")), "{m:?}");
}

#[test]
fn red_paraphrased_recipe_fails() {
    let (_td, lib) = lib_with(&[("platform-a.md", PA)]);
    let m = check_taskbook(RED_PARAPHRASE, &lib);
    assert!(m.iter().any(|x| x.contains("未随书逐字")), "{m:?}");
}

#[test]
fn red_missing_section_fails() {
    let (_td, lib) = lib_with(&[("platform-a.md", PA)]);
    let m = check_taskbook(&GREEN.replace("## 站点配方", "## 备注"), &lib);
    assert!(m.iter().any(|x| x.contains("无「站点配方」节")), "{m:?}");
}

#[test]
fn green_unrelated_taskbook_passes() {
    let (_td, lib) = lib_with(&[("platform-a.md", PA)]);
    assert!(check_taskbook(GREEN_NOSITE, &lib).is_empty());
}

#[test]
fn red_bad_ledger_recipe_is_reported() {
    let (_td, lib) = lib_with(&[("bad.md", "site: bad\n---\n只有说明\n")]);
    assert_eq!(lib.errors.len(), 2, "{:?}", lib.errors);
}

#[test]
fn missing_library_dir_is_an_error_but_check_does_not_block() {
    let lib = Library::load_dir(std::path::Path::new("/nonexistent/fetchtree-recipes"));
    assert!(lib.recipes.is_empty());
    assert!(!lib.errors.is_empty());
    assert!(check_taskbook(GREEN, &lib).is_empty());
}

#[test]
fn whitespace_differences_still_count_as_verbatim() {
    let (_td, lib) = lib_with(&[("platform-a.md", PA)]);
    let spaced = GREEN
        .replace("连点 3 次", "连点  3  次")
        .replace("同一坐标", "同一 坐标");
    assert!(check_taskbook(&spaced, &lib).is_empty());
}

#[test]
fn recipe_text_outside_section_does_not_satisfy_gate() {
    let (_td, lib) = lib_with(&[("platform-a.md", PA)]);
    let tb = "# 任务书 <PLATFORM>\n重载页面，像素程序监测弹窗出现，于其刚出现瞬间在同一坐标连点 3 次\n可关弹窗先按配方处置，关不掉才按登录墙停手回报\n## 站点配方\n见上文\n## 其他\n";
    let m = check_taskbook(tb, &lib);
    assert_eq!(m.len(), 2, "{m:?}");
}

#[test]
fn builtin_library_has_exactly_the_seven_source_platforms() {
    let lib = builtin_recipes();
    let mut sites: Vec<_> = lib.recipes.iter().map(|r| r.site.clone()).collect();
    sites.sort();
    assert_eq!(
        sites,
        vec![
            "amazon",
            "bilibili",
            "platform-a",
            "wechat",
            "x",
            "xiaohongshu",
            "youtube"
        ]
    );
    assert!(lib.errors.is_empty(), "{:?}", lib.errors);
}
