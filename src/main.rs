use gpui::{Application, Entity, Context, Render, Window, div, prelude::*, SharedString};
use std::path::PathBuf;

use gpui_component::{self, Root, ThemeRegistry, Theme};
use std::env;

use reqwest;
use serde::{Deserialize, Serialize};
use dotenv;
mod input;
mod window;
mod tts;
use tokio::{runtime::Handle, task};
use crate::window::{blur_window, get_window_options};
use input::TextInput;
use crate::tts::onnx::synthesize_speech;

pub struct JarvisApp {
    input: Entity<TextInput>,
    _subscription: gpui::Subscription,
    runtime: Handle,
}

#[derive(Serialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    stream: bool,
    messages: Vec<Message>,
    temperature: f32,
    max_tokens: i32,
    top_p: f32,
}

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct Choice {
    message: MessageResponse,
    finish_reason: Option<String>,
}

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct MessageResponse {
    role: String,
    content: String,
}

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct ChatResponse {
    choices: Vec<Choice>,
    usage: Option<Option<Usage>>,
}

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct Usage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
}

async fn cerebras_chat(prompt: String) -> Result<String, reqwest::Error> {
    let api_key = env::var("API_KEY").expect("API_KEY not set");

    let client = reqwest::Client::new();

    let res: ChatResponse = client
        .post("https://api.cerebras.ai/v1/chat/completions")
        .bearer_auth(api_key)
        .json(&ChatRequest {
            model: "qwen-3-235b-a22b-instruct-2507".into(),
            stream: false,
            messages: vec![
                Message {
                    role: "system".into(),
                    content: "You are writing a short spoken script for text-to-speech. Answer concisely and directly in one to three sentences, without extra explanation. Use natural, conversational language and exclamation points only where they help guide emphasis. Avoid symbols, formulas, and parenthetical numeric details like (≈3,959 miles); instead, say phrases such as 'or approximately four thousand miles'. Spell out any symbols or special characters in words (for example: say 'greater than', 'plus', or 'percent' instead of using >, +, or %). Output plain text only: no Markdown, no lists, no bullet points.".into(),
                },
                Message {
                    role: "user".into(),
                    content: prompt.into(),
                }
            ],
            temperature: 0.6,
            max_tokens: 1000,
            top_p: 1.0,
        })
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    Ok(res.choices[0].message.content.trim().to_string())
}

impl JarvisApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self { 
        let input = cx.new(|cx| TextInput::new(window, cx));

        let _subscription = cx.subscribe(&input, |this, _input, text, cx| {  
            this.send_message(text.clone(), cx);  
        });  

        let runtime = Handle::current();

        Self {  
            input,
            _subscription,
            runtime,
        }  
    } 

    pub fn send_message(&mut self, message: String, _cx: &mut Context<Self>) {
        let handle = self.runtime.clone();
        handle.spawn(async move {
            println!("Sending message: {}", message);
            let start_chat = std::time::Instant::now();
            match cerebras_chat(message).await {
                Ok(reply) => {
                    let duration_chat = start_chat.elapsed();
                    println!("Cerebras chat took: {:.2?}", duration_chat);
                    println!("Cerebras reply: {}", reply);
                    let reply_for_tts = reply.clone();
                    let start_tts = std::time::Instant::now();
                    match task::spawn_blocking(move || synthesize_speech(&reply_for_tts)).await {
                        Ok(Ok(())) => {
                            let duration_tts = start_tts.elapsed();
                            println!("TTS generation took: {:.2?}", duration_tts);
                        }
                        Ok(Err(tts_err)) => eprintln!("TTS error: {}", tts_err),
                        Err(join_err) => eprintln!("TTS worker panic: {}", join_err),
                    }
                }
                Err(err) => eprintln!("HTTP error: {}", err),
            }
        });
    }

}

impl Render for JarvisApp {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .rounded_md()
                .h_full()
                .child(self.input.clone())
        }

}

fn main() {
    dotenv::dotenv().ok();
    env_logger::init();

    let rt = tokio::runtime::Runtime::new().expect("Failed to create Tokio runtime");
    let _guard = rt.enter();
    let app = Application::new().with_assets(gpui_component_assets::Assets);


    app.run(move |cx| {
      
        // This must be called before using any GPUI Component features.
        gpui_component::init(cx);

        let theme_name = SharedString::from("macOS Classic Dark");
        
        if let Err(err) = ThemeRegistry::watch_dir(PathBuf::from("./themes"), cx, move |cx| {
            if let Some(theme) = ThemeRegistry::global(cx)
                .themes()
                .get(&theme_name)
                .cloned()
            {
                Theme::global_mut(cx).apply_config(&theme);
            }
        }) {
            eprintln!("Failed to watch themes directory: {}", err);
        }

        let window_opts = get_window_options(cx);
        cx.spawn(async move |cx| {
             
            cx.open_window(window_opts, |window, cx| {
                blur_window(window);
                let view = cx.new(|cx| JarvisApp::new(window, cx));
                // This first level on the window, should be a Root.
                cx.new(|cx| Root::new(view, window, cx))
            })?;

            Ok::<_, anyhow::Error>(())
        })
        .detach();
    });
}