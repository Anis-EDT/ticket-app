//! Business logic: permission checks + assembling DTOs from repositories.
//! Handlers stay thin (parse request -> call service -> return JSON).

pub mod auth;
pub mod dashboard;
pub mod teams;
pub mod tickets;
pub mod users;
