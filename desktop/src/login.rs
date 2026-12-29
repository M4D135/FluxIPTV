use super::*;
use std::sync::mpsc::Sender;

struct Request {
    from: String,
    to: String,
    answer: Sender<bool>,
}

#[derive(Default)]
pub(super) struct Prompt {
    requests: Option<Receiver<Request>>,
    current: Option<Request>,
    pub(super) steps: Option<Receiver<dock_core::CatalogStep>>,
    pub(super) progress: loading::Progress,
}

impl Dock {
    pub(super) fn begin(&mut self, ctx: &Context, source: Source) {
        self.begin_with(ctx, move || Ok(source));
    }

    pub(super) fn begin_with(
        &mut self,
        ctx: &Context,
        resolve: impl FnOnce() -> Result<Source, String> + Send + 'static,
    ) {
        self.notice.clear();
        let (send, requests) = channel();
        let (report, steps) = channel();
        self.prompt = Prompt {
            steps: Some(steps),
            progress: Default::default(),
            requests: Some(requests),
            current: None,
        };
        let wake = ctx.clone();
        self.import = Some(task(ctx, move || {
            let source = resolve()?;
            if let Some(files) = media::selected(&source) {
                return files.map(|catalog| (source, catalog));
            }
            dock_core::load_interactive_progress(
                source,
                |from, to| {
                    let (answer, rx) = channel();
                    if send
                        .send(Request {
                            from: from.into(),
                            to: to.into(),
                            answer,
                        })
                        .is_err()
                    {
                        return false;
                    }
                    wake.request_repaint();
                    // Closing the window, switching profiles or cancelling drops the sender.
                    rx.recv().unwrap_or(false)
                },
                |step| {
                    let active = report.send(step).is_ok();
                    wake.request_repaint();
                    active
                },
            )
        }));
    }

    pub(super) fn confirm_provider(&mut self, ctx: &Context) -> bool {
        if self.import.is_none() || self.desk.person.child {
            self.prompt = Prompt::default();
            return false;
        }
        let prompt = &mut self.prompt;
        if prompt.current.is_none() {
            prompt.current = prompt.requests.as_ref().and_then(|r| r.try_recv().ok());
        }
        let Some(change) = prompt.current.as_ref() else {
            return false;
        };
        let en = self.desk.home.english;
        let mut result = None;
        egui::Modal::new(egui::Id::new("provider-change")).show(ctx,|ui|{
            ui.set_max_width(520.);
            ui.heading(if en {"Allow a different Xtream server?"}else{"Autoriser le changement de serveur Xtream ?"});
            ui.monospace(&change.from);
            ui.strong(if en {"New server"}else{"Serveur proposé"});
            ui.monospace(&change.to);
            ui.label(if en {"This server will receive your username and password. Only accept if your provider has confirmed this address."}else{"Ce serveur recevra votre identifiant et votre mot de passe. N’acceptez que si votre fournisseur vous a confirmé cette adresse."});
            if change.to.starts_with("http:"){ui.colored_label(Color::LIGHT_RED, if en {"Unencrypted HTTP connection."}else{"Connexion HTTP en clair."});}
            ui.horizontal(|ui|{
                if ui.button(if en {"Cancel"}else{"Annuler"}).clicked() || ui.input(|i|i.key_pressed(Key::Escape)) { result=Some(false); }
                else if ui.button(if en {"Allow this server"}else{"Autoriser ce serveur"}).clicked(){ result=Some(true); }
            });
        });
        if let Some(ok) = result {
            if let Some(change) = prompt.current.take() {
                let _ = change.answer.send(ok);
            }
        }
        true
    }
}
