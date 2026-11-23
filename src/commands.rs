pub struct Command {
    pub name: &'static str,
    pub description: &'static str,
}

pub const COMMANDS: &[Command] = &[
    Command { name: "/help", description: "Show available commands" },
    Command { name: "/market", description: "World markets board with a 3D globe" },
    Command { name: "/chart", description: "Price chart: /chart <symbol> [1d|5d|1m|6m|1y|5y|max]" },
    Command { name: "/theme", description: "Change the UI style: /theme [name]" },
    Command { name: "/quote", description: "Live price: /quote <market> <symbol>" },
    Command { name: "/markets", description: "List markets and example symbols" },
    Command { name: "/metals", description: "Gold, silver, platinum, palladium, copper at a glance" },
    Command { name: "/gold", description: "Gold price from every source · /gold news" },
    Command { name: "/silver", description: "Silver price · /silver news" },
    Command { name: "/platinum", description: "Platinum price · /platinum news" },
    Command { name: "/palladium", description: "Palladium price · /palladium news" },
    Command { name: "/copper", description: "Copper price · /copper news" },
    Command { name: "/clear", description: "Clear the conversation" },
    Command { name: "/exit", description: "Quit Ralph" },
];

/// Commands whose name starts with the first word of `input`. Empty unless `input` starts with `/`.
pub fn suggestions(input: &str) -> Vec<&'static Command> {
    if !input.starts_with('/') {
        return Vec::new();
    }
    let word = input.split_whitespace().next().unwrap_or("/");
    COMMANDS.iter().filter(|c| c.name.starts_with(word)).collect()
}
