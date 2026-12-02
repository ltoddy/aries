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
    let active_alias = setting.active_alias();
    let (alias_header, provider_header) = ("Alias", "Provider");
    let (mut alias_width, mut provider_width) = (alias_header.len(), provider_header.len());
    let models = setting.models();
    let mut rows = Vec::with_capacity(models.len());

    for (alias, model) in models {
        let label = if active_alias == Some(alias) {
            Cow::from(format!("{alias} (default)"))
        } else {
            Cow::from(alias)
        };
        let provider = model.provider().as_str();
        alias_width = alias_width.max(label.chars().count());
        provider_width = provider_width.max(provider.len());
        rows.push((label, provider, model.model()));
    }

    writeln!(output, "{alias_header:<alias_width$}  {provider_header:<provider_width$}  Model")?;
    for (alias, provider, model) in rows {
        writeln!(output, "{alias:<alias_width$}  {provider:<provider_width$}  {model}")?;
    }
    Ok(())
}
