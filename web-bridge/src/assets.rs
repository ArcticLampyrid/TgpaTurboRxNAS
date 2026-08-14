use std::future::Future;
use tower_embed::{Embed, ServeEmbed};

#[derive(Embed)]
#[embed(folder = "assets")]
pub struct Assets;

pub fn serve() -> ServeEmbed<Assets> {
    ServeEmbed::new()
}
