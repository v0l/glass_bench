use glass_bench::ui::styling;

fn main() {
    let json = std::env::args().skip(1).any(|a| a == "--json");
    if json {
        println!("{}", styling::render_json());
    } else {
        print!("{}", styling::render_text());
    }
}
