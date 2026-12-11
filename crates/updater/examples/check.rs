//! Prints what the updater would do, without changing anything.
//!
//! ```sh
//! TIMETRACE_VERSION=0.0.1 cargo run -p timetrace-updater --example check
//! ```
//!
//! For a private repository, pass a token:
//! `TIMETRACE_UPDATE_TOKEN=$(gh auth token) ...`

fn main() {
    let updater = timetrace_updater::Updater::from_env();
    println!(
        "current {} · {}/{}",
        updater.current, updater.owner, updater.repo
    );
    match updater.check(true) {
        Ok(None) => println!("up to date"),
        Ok(Some(release)) => {
            println!("available: {} ({})", release.tag_name, release.html_url);
            match release.platform_asset() {
                Some(asset) => println!(
                    "asset: {} ({} bytes)\n{}",
                    asset.name, asset.size, asset.browser_download_url
                ),
                None => println!(
                    "no asset for this platform (expected {})",
                    timetrace_updater::platform_asset_name()
                ),
            }
        }
        Err(err) => {
            eprintln!("check failed: {err}");
            std::process::exit(1);
        }
    }
}
