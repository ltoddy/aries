pub mod add;
pub mod default;
pub mod list;
pub mod rm;

use std::borrow::Cow;
use std::io::{self, Write};

use aries_settings::Setting;
use clap::Subcommand;

use self::add::AddModelArgs;
use self::default::DefaultModelArgs;
use self::list::ListModelArgs;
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
    let _ = write_models(io::stdout().lock(), setting);
}

fn write_models(mut output: impl Write, setting: &Setting) -> io::Result<()> {
    let rows: Vec<_> = setting
        .models
        .iter()
        .map(|model| {
            let alias = model.alias();
            let label = if alias == setting.active {
                Cow::from(format!("{alias} (default)"))
            } else {
                Cow::from(alias)
            };
            (label, model.provider().as_str(), model.model())
        })
        .collect();

    let (alias_header, provider_header) = ("Alias", "Provider");
    let (alias_width, provider_width) = rows.iter().fold(
        (alias_header.len(), provider_header.len()),
        |(alias_width, provider_width), (alias, provider, _)| {
            (alias_width.max(alias.chars().count()), provider_width.max(provider.len()))
        },
    );

    writeln!(output, "{alias_header:<alias_width$}  {provider_header:<provider_width$}  Model")?;
    for (alias, provider, model) in rows {
        writeln!(output, "{alias:<alias_width$}  {provider:<provider_width$}  {model}")?;
    }
    Ok(())
}
