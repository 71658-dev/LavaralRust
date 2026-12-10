use laravel::db;
use laravel::model::update;
use laravel::prelude::*;

use super::menu_items::menu_url;
use crate::models::MenuItem;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Move {
    direction: Direction,
}

/// Swaps the item with its neighbour among the items sharing its parent, then numbers them all afresh.
pub async fn update(menu_item: MenuItem, Valid(form): Valid<Move>) -> laravel::Result<Redirect> {
    let mut siblings = MenuItem::query()
        .filter(MenuItem::locale.eq(menu_item.locale) & MenuItem::parent_id.eq(menu_item.parent_id))
        .order_by(MenuItem::position.asc())
        .order_by(MenuItem::id.asc())
        .get()
        .await?;

    let index = siblings
        .iter()
        .position(|sibling| sibling.id == menu_item.id)
        .unwrap_or_default();
    let other = match form.direction {
        Direction::Up => index.checked_sub(1),
        Direction::Down => Some(index + 1).filter(|other| *other < siblings.len()),
    };
    let Some(other) = other else {
        return Ok(Redirect::to(menu_url(menu_item.locale)));
    };
    siblings.swap(index, other);

    db::transaction(async |_| {
        for (position, sibling) in siblings.iter_mut().enumerate() {
            let position = position as i32;
            if sibling.position != position {
                update!(sibling { position }).await?;
            }
        }
        Ok(())
    })
    .await?;
    MenuItem::forget_menus().await?;

    Ok(Redirect::to(menu_url(menu_item.locale)))
}
