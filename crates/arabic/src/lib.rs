//! Arabic in a terminal: which words, paragraphs and sides a screen has, and
//! what text to draw for them.

mod command;
pub mod isolate;
pub mod layout;
pub mod letters;
pub mod paragraphs;
pub mod regions;
pub mod shapes;
pub mod side;
pub mod words;

#[cfg(test)]
mod testing;
