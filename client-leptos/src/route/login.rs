use crate::constants::KEY_ENTER;
use crate::dom::get_email;
use crate::dom::get_input_value;
use crate::transport::send_data_sync;
use leptos::ev;
use leptos::html::*;
use leptos::prelude::*;
use shared::DataLoginParams;
use shared::DataParams;

pub fn app_login(msg: String) -> AnyView {
    div()
        .class("block-login")
        .child((
            input()
                .r#type("text")
                .class("login-input")
                .id("1")
                .name("_"),
            input()
                .r#type("text")
                .class("login-input")
                .id("2")
                .name("_")
                .on(ev::keydown, move |e| {
                    if e.key() == KEY_ENTER {
                        send_data_sync(DataParams::Login(DataLoginParams {
                            email: get_email(),
                            login: get_input_value("1"),
                            pass: get_input_value("2"),
                        }));
                    }
                }),
            div().child(msg),
        ))
        .into_any()
}
