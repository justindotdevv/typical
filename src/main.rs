mod app;
mod history;
mod layout;
mod passage;
mod render;

use std::io;
use std::time::Duration;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};

use app::{App, Screen};
use render::Renderer;

fn main() -> io::Result<()> {
    terminal::enable_raw_mode()?;

    let mut stdout = io::stdout();
    stdout.execute(EnterAlternateScreen)?;
    stdout.execute(cursor::Hide)?;

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = terminal::disable_raw_mode();
        let _ = io::stdout().execute(LeaveAlternateScreen);
        let _ = io::stdout().execute(cursor::Show);
        default_hook(info);
    }));

    let result = run();

    let _ = terminal::disable_raw_mode();
    stdout.execute(LeaveAlternateScreen)?;
    stdout.execute(cursor::Show)?;

    result
}

fn run() -> io::Result<()> {
    let (cols, rows) = terminal::size()?;
    let mut app = App::new(cols, rows);
    let mut renderer = Renderer::new(cols, rows);

    loop {
        // Check timed mode expiry.
        app.check_time_limit();

        renderer.compose(&app);
        renderer.flush()?;

        let timeout = match app.screen {
            Screen::Typing if app.started_at.is_some() => Duration::from_millis(100),
            _ => Duration::from_millis(500),
        };

        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) => {
                    if key.kind != KeyEventKind::Press {
                        continue;
                    }

                    if key.modifiers.contains(KeyModifiers::CONTROL)
                        && key.code == KeyCode::Char('c')
                    {
                        break;
                    }

                    match app.screen {
                        Screen::Menu => match key.code {
                            KeyCode::Up | KeyCode::Char('k') => app.menu_up(),
                            KeyCode::Down | KeyCode::Char('j') => app.menu_down(),
                            KeyCode::Enter => app.menu_select(),
                            KeyCode::Esc | KeyCode::Char('q') => break,
                            _ => {}
                        },
                        Screen::Typing => match key.code {
                            KeyCode::Esc => app.back_to_menu(),
                            KeyCode::Backspace => app.backspace(),
                            KeyCode::Char(c) => app.type_char(c),
                            _ => {}
                        },
                        Screen::Results => match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => break,
                            KeyCode::Char('r') => {
                                app.restart();
                                let (cols, rows) = terminal::size()?;
                                renderer.resize(cols, rows);
                            }
                            KeyCode::Char('m') => {
                                app.back_to_menu();
                                let (cols, rows) = terminal::size()?;
                                renderer.resize(cols, rows);
                            }
                            _ => {}
                        },
                        Screen::History => match key.code {
                            KeyCode::Esc => app.back_to_menu(),
                            KeyCode::Up | KeyCode::Char('k') => app.history_up(),
                            KeyCode::Down | KeyCode::Char('j') => app.history_down(),
                            _ => {}
                        },
                    }
                }
                Event::Resize(cols, rows) => {
                    app.handle_resize(cols, rows);
                    renderer.resize(cols, rows);
                }
                _ => {}
            }
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}
