pub mod add;
pub mod default;
pub mod list;
mod prompt;
pub mod rm;

use aries_settings::Setting;
use clap::Subcommand;

use self::add::AddModelArgs;
use self::default::DefaultModelArgs;
use self::list::ListModelArgs;
pub use self::prompt::prompt_model;
use self::rm::RmModelArgs;

#[derive(Subcommand, Debug, Clone)]
pub enum ModelCommand {
    #[command(about = "Add a new model configuration")]
    Add(AddModelArgs),
    #[command(about = "Set the default model")]
    Default(DefaultModelArgs),
    #[command(about = "List all configured models")]
    List(ListModelArgs),
    #[command(about = "Remove a model configuration")]
    Rm(RmModelArgs),
}

fn print_models(setting: &Setting) {
    let active = setting.active_key();
    let header = "Provider";
    let width = setting
        .models()
        .map(|model| model.provider.as_str().chars().count())
        .fold(header.len(), usize::max);

    println!("{header:<width$}  Model");
    for model in setting.models() {
        let provider = model.provider.as_str();
        let marker = if active == Some(model.key()) { " (default)" } else { "" };
        println!("{provider:<width$}  {}{marker}", model.model);
    }
}
