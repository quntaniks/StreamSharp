use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlInputElement as Input, HtmlVideoElement as Video, Url};
fn clock(t: f64) -> String {
    let n = t as u32;
    format!("{}:{:02}", n / 60, n % 60)
}
#[wasm_bindgen]
pub struct Controls {
    doc: Document,
    video: Video,
    blob: Option<String>,
    temporal: bool,
}
#[wasm_bindgen]
impl Controls {
    #[wasm_bindgen(constructor)]
    pub fn new(doc: Document, video: Video) -> Controls {
        Controls {
            doc,
            video,
            blob: None,
            temporal: true,
        }
    }
    pub fn media(&mut self, file: web_sys::File) -> Result<(), JsValue> {
        let src = Url::create_object_url_with_blob(&file)?;
        if let Some(old) = self.blob.replace(src.clone()) {
            Url::revoke_object_url(&old)?;
        }
        self.text("name", &file.name());
        self.hide("tag", true);
        self.hide("error", true);
        self.video.set_loop(false);
        self.video.set_muted(false);
        self.video.set_src(&src);
        let _ = self.video.play();
        Ok(())
    }
    pub fn act(&mut self, id: &str) {
        let v = &self.video;
        match id {
            "open" => self.input("file").click(),
            "play" | "stage" => {
                if v.paused() {
                    let _ = v.play();
                } else {
                    let _ = v.pause();
                }
            }
            "full" => {
                if self.doc.fullscreen_element().is_some() {
                    self.doc.exit_fullscreen()
                } else {
                    let _ = self.el("stage").request_fullscreen();
                }
            }
            "audio" => v.set_muted(!v.muted()),
            "seek" => {
                if v.duration().is_finite() {
                    v.set_current_time(self.number("seek") * v.duration() / 1000.)
                }
            }
            "neural" => self.temporal = true,
            "light" => self.temporal = false,
            "reset" => {
                self.temporal = true;
                self.input("enabled").set_checked(true);
                self.input("compare").set_checked(false);
                for (key, val) in [("sharp", "65"), ("clean", "35"), ("wipe", "50")] {
                    self.input(key).set_value(val)
                }
            }
            "error" => {
                self.hide("error", false);
                self.text(
                    "error",
                    "Unable to decode this file. Try an H.264 MP4 or WebM.",
                );
            }
            _ => {}
        }
        self.refresh()
    }
    pub fn refresh(&self) {
        let checked = self.input("enabled").checked();
        let compare = checked && self.input("compare").checked();
        for key in ["wipe", "before", "after", "line"] {
            self.hide(key, !compare)
        }
        let _ = self
            .el("line")
            .set_attribute("style", &format!("left:{}%", self.number("wipe")));
        let _ = self
            .el("neural")
            .set_attribute("aria-pressed", if self.temporal { "true" } else { "false" });
        let _ = self
            .el("light")
            .set_attribute("aria-pressed", if self.temporal { "false" } else { "true" });
        for id in ["sharp", "clean"] {
            let n = self.number(id);
            self.text(&format!("{id}Val"), &format!("{n}%"));
            self.paint(id, n)
        }
        self.text(
            "source",
            &format!(
                "{} × {}",
                self.video.video_width(),
                self.video.video_height()
            ),
        );
        let play = if self.video.paused() {
            "M6 4v16l13-8z"
        } else {
            "M7 5v14M17 5v14"
        };
        let sound = if self.video.muted() {
            "M16 10l5 5m0-5-5 5"
        } else {
            "M16 9q3 3 0 6M19 6q6 6 0 12"
        };
        for (key, path) in [
            ("play", play.to_owned()),
            ("audio", format!("M3 9h4l5-5v16l-5-5H3z{sound}")),
        ] {
            let _ = self
                .el(key)
                .query_selector("path")
                .unwrap()
                .unwrap()
                .set_attribute("d", &path);
        }
        self.progress();
    }
    pub fn progress(&self) {
        let time = self.video.current_time();
        let duration = self.video.duration();
        if duration.is_finite() && duration > 0. {
            self.text("clock", &clock(time));
            self.text("duration", &clock(duration));
            self.input("seek")
                .set_value_as_number(time / duration * 1000.);
            self.paint("seek", time / duration * 100.);
        }
    }
    pub fn config(&self) -> Vec<f32> {
        vec![
            self.number("sharp") as f32,
            self.number("clean") as f32,
            self.temporal as u8 as f32,
            if self.input("compare").checked() {
                self.number("wipe") as f32
            } else {
                0.
            },
            self.input("enabled").checked() as u8 as f32,
        ]
    }
}
impl Controls {
    fn el(&self, id: &str) -> Element {
        self.doc.get_element_by_id(id).unwrap()
    }
    fn input(&self, id: &str) -> Input {
        self.el(id).unchecked_into()
    }
    fn number(&self, id: &str) -> f64 {
        self.input(id).value_as_number()
    }
    fn text(&self, id: &str, s: &str) {
        self.el(id).set_text_content(Some(s))
    }
    fn paint(&self, id: &str, n: f64) {
        let _ = self.input(id).style().set_property("--p", &format!("{n}%"));
    }
    fn hide(&self, id: &str, yes: bool) {
        let _ = self.el(id).toggle_attribute_with_force("hidden", yes);
    }
}
