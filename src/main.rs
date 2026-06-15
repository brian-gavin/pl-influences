use pl_family_tree::demo;

const URL_RS: &str = "/wiki/Rust_(programming_language)";
const URL_C: &str = "/wiki/C_(programming_language)";

fn main() {
    println!("{}", URL_RS);
    demo("Rust", URL_RS);
    println!();
    println!("{}", URL_C);
    demo("C", URL_C);
}
