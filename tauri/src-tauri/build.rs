fn main() {
    // `cargo clippy` and `cargo test` of the workspace compile the app without the front end having been built, and the Tauri
    // macros insist that the folder of the front end exists.
    let dist = std::path::Path::new("../dist");
    if !dist.exists() {
        std::fs::create_dir_all(dist).expect("the folder of the front end can be created");
    }
    // The built docs are a bundled resource (`help`, SIDEREA-258) and Tauri's build step insists that the folder exists. `cargo test` and
    // `cargo clippy` run without a docs build, so the folder may be empty: the help window then says how to build the docs, and `tauri build`
    // builds them first (`beforeBuildCommand`).
    let docs = std::path::Path::new("../../docs/.vitepress/dist");
    if !docs.exists() {
        std::fs::create_dir_all(docs).expect("the folder of the built docs can be created");
    }
    tauri_build::build()
}
