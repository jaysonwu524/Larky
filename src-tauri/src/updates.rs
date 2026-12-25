use super::*;
use semver::Version;
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/jaysonwu524/Larky/releases/latest";
const PAGE: &str = "https://github.com/jaysonwu524/Larky/releases";
const INVALID: &str = "无法识别 GitHub 发布版本。";
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}
fn stable(tag: &str) -> Result<Version> {
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| INVALID)?;
    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err(INVALID.into());
    }
    Ok(version)
}
fn newer(release: Release, current: &str) -> Result<Option<String>> {
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let version = stable(&release.tag_name)?;
    Ok((version > stable(current)?).then_some(release.tag_name))
}
#[tauri::command]
pub async fn check_update() -> Result<Option<String>> {
    const NETWORK: &str = "暂时无法连接 GitHub，请稍后重试。";
    let response = reqwest::Client::builder()
        .user_agent("Larky")
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| NETWORK)?
        .get(LATEST)
        .send()
        .await
        .map_err(|_| NETWORK)?;
    match response.status().as_u16() {
        404 => Err("GitHub 暂无可用的正式版。".into()),
        403 | 429 => Err("GitHub 限制了请求频率，请稍后再试。".into()),
        200 => newer(
            response.json().await.map_err(|_| INVALID)?,
            env!("CARGO_PKG_VERSION"),
        ),
        _ => Err(NETWORK.into()),
    }
}
#[tauri::command]
pub fn open_release(tag: String) -> Result<()> {
    stable(&tag)?;
    open::that(format!("{PAGE}/tag/{tag}")).map_err(|_| "无法打开浏览器。".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_stable_releases_and_reject_paths() {
        let release = |tag: &str| Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
        };
        assert_eq!(
            newer(release("v0.10.0"), "0.9.9").unwrap().as_deref(),
            Some("v0.10.0")
        );
        for tag in ["v0.9.9", "0.8.11"] {
            assert!(newer(release(tag), "0.9.9").unwrap().is_none());
        }
        for tag in ["v1.0.0/../", "v1.0.0?x", "v1.0.0-beta.1", "v0.1.9+build"] {
            assert!(stable(tag).is_err());
        }
        assert!(newer(
            Release {
                prerelease: true,
                ..release("1.0.0")
            },
            "0.9.9"
        )
        .unwrap()
        .is_none());
    }
}
