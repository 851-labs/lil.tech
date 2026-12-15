use crate::{App, Catalog, Event, Runtime};
use std::time::Duration;

// The window transport uses a worker thread. WASI builds exercise the same
// protocols in the foreground through --headless and --mcp.
#[cfg(any(
    all(test, not(target_family = "wasm")),
    all(feature = "native", target_os = "macos")
))]
mod live;
#[cfg(all(feature = "native", target_os = "macos"))]
mod macos;

/// A standalone app entry point. Each invocation owns its own model.
/// `--headless`, `--mcp` and `--inspect` work without a window server.
/// The native window and renderer require macOS and the `native` feature.
///
/// Use `--live-cli` or `--live-mcp` to control the running window over
/// standard input and output. Closing standard input leaves the window
/// running. Closing the window ends the app.
#[derive(Clone, Debug)]
pub struct Window<'a> {
    title: &'a str,
    width: f32,
    height: f32,
    minimum: (f32, f32),
    system_style: bool,
    unified: bool,
}

impl<'a> Window<'a> {
    /// Set the title and initial size in window points. The default minimum
    /// is one point in each dimension. Sizes are validated when the app runs.
    pub fn new(title: &'a str, width: f32, height: f32) -> Self {
        Self {
            title,
            width,
            height,
            minimum: (1., 1.),
            system_style: false,
            unified: false,
        }
    }

    /// Use the system title bar above the content. The host supplies
    /// [Ui::system_style](crate::Ui::system_style) to the window's view.
    /// A headless session still uses the app's portable layout.
    #[must_use]
    pub fn system_style(mut self) -> Self {
        self.system_style = true;
        self.unified = false;
        self
    }

    /// Extend the system-style layout into the title bar, preserving the
    /// window buttons at the top left. Reserve at least 84 × 44 points for
    /// them. Unhandled presses in the top 52 points can drag the window.
    #[must_use]
    pub fn unified_titlebar(mut self) -> Self {
        self.system_style = true;
        self.unified = true;
        self
    }

    /// Set the minimum width and height in points for the window and previews.
    /// Each must be finite, at least one and within the initial size.
    #[must_use]
    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.minimum = (width, height);
        self
    }

    /// Run with the process arguments, excluding the executable. With no
    /// arguments, open the native window. See [Self::run_with] for options.
    pub fn run(self, app: impl App) -> Result<(), String> {
        self.run_with(app, std::env::args().skip(1))
    }

    /// Run with arguments excluding the executable and any app-specific options.
    /// Leading `--size WIDTH HEIGHT` and `--action 'ID [TEXT]'` options apply
    /// in order at time zero. Each dimension must be an integer from 1 to
    /// 8192 points and meet the configured minimum. The action ID and
    /// optional text share one argument, split at the first space.
    ///
    /// Finish with one mode, or use `--help` to list them. Invalid arguments
    /// and rejected startup actions return an error before a window opens.
    pub fn run_with<A: App>(
        self,
        app: A,
        args: impl IntoIterator<Item = String>,
    ) -> Result<(), String> {
        let catalog = Catalog::new(A::ACTIONS).map_err(|e| e.to_string())?;
        let validate_size = |w: f32, h: f32| {
            let (min_w, min_h) = self.minimum;
            if w.is_finite()
                && h.is_finite()
                && (1.0..=w).contains(&min_w)
                && (1.0..=h).contains(&min_h)
            {
                Ok(())
            } else {
                Err(format!(
                    "invalid window size {w} × {h}. Minimum size is {min_w} × {min_h}"
                ))
            }
        };
        validate_size(self.width, self.height)?;
        let mut runtime = Runtime::new(app, self.width, self.height);
        let mut args = args.into_iter().peekable();
        while matches!(args.peek().map(String::as_str), Some("--action" | "--size")) {
            let arg = args.next().unwrap();
            if arg == "--action" {
                let line = args.next().ok_or("expected an action ID after --action")?;
                let (name, text) = line
                    .split_once(' ')
                    .map_or((line.as_str(), None), |(name, text)| (name, Some(text)));
                runtime.invoke(Duration::ZERO, name, text)?;
            } else {
                let mut dimension = || {
                    args.next()
                        .and_then(|s| s.parse::<u16>().ok())
                        .filter(|v| (1..=8192).contains(v))
                        .map(f32::from)
                        .ok_or("expected width and height from 1 to 8192")
                };
                let (width, height) = (dimension()?, dimension()?);
                validate_size(width, height)?;
                runtime.input(Duration::ZERO, Event::Resize { width, height });
            }
        }
        let args = args.collect::<Vec<_>>();
        let args = args.iter().map(String::as_str).collect::<Vec<_>>();
        let status = |r: &Runtime<A>| r.model().status();
        match args.as_slice() {
            ["--headless"] => catalog
                .stdio_with_text(&mut runtime, status, Runtime::invoke_key)
                .map_err(|e| e.to_string()),
            ["--mcp"] => catalog
                .mcp_with_text(&mut runtime, status, Runtime::invoke_key)
                .map_err(|e| e.to_string()),
            ["--inspect"] => {
                runtime.draw(Duration::ZERO);
                println!("{}", runtime.inspect());
                Ok(())
            }
            ["--help"] | ["-h"] => {
                println!(
                    "{} [--size WIDTH HEIGHT] [--action 'ID [TEXT]']... [--headless | --mcp | --inspect | --live-cli | --live-mcp | --smoke MS | --render [1|2 [light|dark]]]",
                    self.title
                );
                println!(
                    "Read one action per line in headless mode. Use list to discover actions and status to inspect the model."
                );
                println!(
                    "Use --live-cli or --live-mcp for stdio on the running window. Append --smoke MS for an invisible timed run."
                );
                Ok(())
            }
            []
            | ["--smoke", _]
            | ["--render"]
            | ["--render", "1" | "2"]
            | ["--render", "1" | "2", "light" | "dark"]
            | ["--live-cli" | "--live-mcp"]
            | ["--live-cli" | "--live-mcp", "--smoke", _] => {
                #[cfg(all(feature = "native", target_os = "macos"))]
                {
                    macos::run(self, runtime, &args)
                }
                #[cfg(not(all(feature = "native", target_os = "macos")))]
                {
                    Err("native rendering requires macOS and the native feature. Try --headless or --inspect".into())
                }
            }
            _ => Err("unrecognized arguments. See --help".into()),
        }
    }
}
