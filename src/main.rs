mod config;
mod github;
mod ui;
mod main_search_helpers;

use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use tokio::sync::mpsc;

use config::Config;
use github::GitHubClient;
use ui::{render, App};
use main_search_helpers::{find_next_match, find_prev_match};

#[derive(Debug)]
enum AppEvent {
    LoadRepos(Vec<github::Repository>),
    LoadRuns(github::WorkflowRunsResponse),
    LoadJobs(github::JobsResponse),
    LoadLogs(String),
    Error(String),
}

#[tokio::main]
async fn main() -> Result<()> {
    run().await
}

async fn run() -> Result<()> {
    // Load configuration
    let config = Config::load()?;
    
    // Create GitHub client with new auth config
    let client = GitHubClient::new(config.github.auth)?;

    // Set up terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create initial app state
    let mut app = App::new();

    // Create channel for background tasks
    let (tx, mut rx) = mpsc::channel(32);

    // Load initial repos
    app.is_loading = true;
    let tx_clone = tx.clone();
    let client_clone = client.clone();
    tokio::spawn(async move {
        match client_clone.list_user_repos().await {
            Ok(repos) => {
                let _ = tx_clone.send(AppEvent::LoadRepos(repos)).await;
            }
            Err(e) => {
                let _ = tx_clone
                    .send(AppEvent::Error(format!("Failed to load repos: {}", e)))
                    .await;
            }
        }
    });

    // Main event loop
    loop {
        terminal.draw(|f| render::render(f, &app))?;

        if app.should_quit {
            break;
        }

        // Handle events with timeout
        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    handle_key_event(&mut app, key.code, &client, &tx).await;
                }
            }
        }

        // Handle async events
        while let Ok(event) = rx.try_recv() {
            match event {
                AppEvent::LoadRepos(repos) => {
                    app.repos = repos;
                    app.is_loading = false;
                }
                AppEvent::LoadRuns(response) => {
                    // Filter and organize runs with main/master first
                    let all_runs = response.workflow_runs;
                    app.workflow_runs.clear();
                    
                    // First: Add up to 3 main/master runs
                    let main_runs: Vec<_> = all_runs
                        .iter()
                        .filter(|r| {
                            r.head_branch.as_deref() == Some("main") 
                            || r.head_branch.as_deref() == Some("master")
                        })
                        .take(3)
                        .cloned()
                        .collect();
                    app.workflow_runs.extend(main_runs);
                    
                    // Second: Add recent runs (not already included)
                    let recent_runs: Vec<_> = all_runs
                        .iter()
                        .filter(|r| !app.workflow_runs.iter().any(|wr| wr.id == r.id))
                        .take(5)
                        .cloned()
                        .collect();
                    app.workflow_runs.extend(recent_runs);
                    
                    // Third: Add up to 3 failed runs (not already in list)
                    let failed_runs: Vec<_> = all_runs
                        .iter()
                        .filter(|r| r.is_failure() && !app.workflow_runs.iter().any(|wr| wr.id == r.id))
                        .take(3)
                        .cloned()
                        .collect();
                    app.workflow_runs.extend(failed_runs);
                    
                    // Fourth: Add up to 3 successful runs (not already in list)
                    let successful_runs: Vec<_> = all_runs
                        .iter()
                        .filter(|r| r.is_success() && !app.workflow_runs.iter().any(|wr| wr.id == r.id))
                        .take(3)
                        .cloned()
                        .collect();
                    app.workflow_runs.extend(successful_runs);
                    
                    app.is_loading = false;
                }
                AppEvent::LoadJobs(response) => {
                    // Sort jobs with failed ones first
                    let mut jobs = response.jobs;
                    jobs.sort_by(|a, b| {
                        match (a.is_failed(), b.is_failed()) {
                            (true, false) => std::cmp::Ordering::Less,
                            (false, true) => std::cmp::Ordering::Greater,
                            _ => std::cmp::Ordering::Equal,
                        }
                    });
                    app.jobs = jobs;
                    app.is_loading = false;
                }
                AppEvent::LoadLogs(logs) => {
                    app.logs = logs.clone();
                    // Auto-scroll to first error/warning line
                    if let Some(error_line) = app.logs.lines().enumerate().find_map(|(idx, line)| {
                        let line_lower = line.to_lowercase();
                        // Look for actual error patterns
                        if line_lower.contains("error:") 
                            || line_lower.contains("error ")
                            || line_lower.contains("fatal") 
                            || (line_lower.contains("failed") && !line_lower.starts_with("##"))
                            || line_lower.starts_with("error")
                        {
                            Some(idx)
                        } else {
                            None
                        }
                    }) {
                        // Scroll so error is a few lines from top of viewport
                        app.log_scroll = error_line.saturating_sub(2);
                    } else {
                        // No error found, start at top
                        app.log_scroll = 0;
                    }
                    app.is_loading = false;
                }
                AppEvent::Error(msg) => {
                    app.error_message = Some(msg);
                    app.is_loading = false;
                }
            }
        }
    }

    // Cleanup terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    Ok(())
}

async fn handle_key_event(
    app: &mut App,
    key: KeyCode,
    client: &GitHubClient,
    tx: &mpsc::Sender<AppEvent>,
) {
    // Handle search mode separately
    if app.search_mode {
        match key {
            KeyCode::Enter => {
                // Jump to next match (handled by screen-specific logic)
                find_next_match(app);
            }
            KeyCode::Char('n') => {
                // Jump to next match
                find_next_match(app);
            }
            KeyCode::Char('N') => {
                // Jump to previous match
                find_prev_match(app);
            }
            KeyCode::Backspace => {
                app.search_query.pop();
                app.search_match_index = 0;
            }
            KeyCode::Esc => {
                app.search_mode = false;
                app.search_query.clear();
                app.search_match_index = 0;
            }
            KeyCode::Char(c) => {
                // Any other character adds to search query
                app.search_query.push(c);
                app.search_match_index = 0; // Reset to first match when query changes
            }
            _ => {}
        }
        return;
    }

    // Handle repo select screen separately to support typing
    if matches!(app.current_screen, ui::app::Screen::RepoSelect) {
        match key {
            KeyCode::Char(c) => {
                // Any character adds to filter (including 'q')
                app.repo_filter.push(c);
                app.repo_list_state = 0;
            }
            KeyCode::Backspace => {
                app.repo_filter.pop();
                app.repo_list_state = 0;
            }
            KeyCode::Esc => {
                if !app.repo_filter.is_empty() {
                    // Clear filter if it exists
                    app.repo_filter.clear();
                    app.repo_list_state = 0;
                } else {
                    // Quit if filter is empty
                    app.quit();
                }
            }
            KeyCode::Up => app.move_selection_up(),
            KeyCode::Down => app.move_selection_down(),
            KeyCode::Enter => handle_enter_key(app, client, tx).await,
            _ => {}
        }
        return;
    }

    // Handle all other screens
    match key {
        KeyCode::Esc => {
            app.error_message = None;
            app.last_key_press = None; // Reset on Esc
            app.go_back();
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.move_selection_up();
            app.last_key_press = None;
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.move_selection_down();
            app.last_key_press = None;
        }
        KeyCode::Char('g') => {
            // Check if this is 'gg' (double g to jump to top)
            if app.last_key_press == Some('g') {
                app.jump_to_top();
                app.last_key_press = None;
            } else {
                app.last_key_press = Some('g');
            }
        }
        KeyCode::Char('G') => {
            // G to jump to bottom
            app.jump_to_bottom();
            app.last_key_press = None;
        }
        KeyCode::Char('/') => {
            // Enter search mode
            app.search_mode = true;
            app.search_query.clear();
            app.search_match_index = 0;
            app.last_key_press = None;
        }
        KeyCode::Char('n') if !app.search_query.is_empty() => {
            // Next search match (if we have a search query)
            find_next_match(app);
            app.last_key_press = None;
        }
        KeyCode::Char('N') if !app.search_query.is_empty() => {
            // Previous search match
            find_prev_match(app);
            app.last_key_press = None;
        }
        KeyCode::Char('d') if matches!(app.last_key_press, Some('d')) => {
            // Ctrl+d for half-page down (handled below with modifier)
            app.last_key_press = None;
        }
        KeyCode::Char('u') if matches!(app.last_key_press, Some('u')) => {
            // Ctrl+u for half-page up (handled below with modifier)
            app.last_key_press = None;
        }
        KeyCode::PageUp => {
            // Scroll up by 10 items/lines
            for _ in 0..10 {
                app.move_selection_up();
            }
            app.last_key_press = None;
        }
        KeyCode::PageDown => {
            // Scroll down by 10 items/lines
            for _ in 0..10 {
                app.move_selection_down();
            }
            app.last_key_press = None;
        }
        KeyCode::Enter => {
            handle_enter_key(app, client, tx).await;
            app.last_key_press = None;
        }
        _ => {
            // Reset last key press on any other key
            app.last_key_press = None;
        }
    }
}

async fn handle_enter_key(app: &mut App, client: &GitHubClient, tx: &mpsc::Sender<AppEvent>) {
    match app.current_screen {
        ui::app::Screen::RepoSelect => {
            if let Some(repo) = app.get_selected_repo().cloned() {
                let owner = repo.owner.login.clone();
                let repo_name = repo.name.clone();
                
                app.selected_repo = Some(repo);
                app.navigate_to(ui::app::Screen::WorkflowRuns);
                
                // Load workflow runs
                app.is_loading = true;
                let tx_clone = tx.clone();
                let client_clone = client.clone();
                
                tokio::spawn(async move {
                    match client_clone.list_workflow_runs(&owner, &repo_name, 50).await {
                        Ok(runs) => {
                            let _ = tx_clone.send(AppEvent::LoadRuns(runs)).await;
                        }
                        Err(e) => {
                            let _ = tx_clone
                                .send(AppEvent::Error(format!("Failed to load workflow runs: {}", e)))
                                .await;
                        }
                    }
                });
            }
        }
        ui::app::Screen::WorkflowRuns => {
            if let Some(run) = app.get_selected_run().cloned() {
                let repo = app.selected_repo.as_ref().unwrap().clone();
                let owner = repo.owner.login.clone();
                let repo_name = repo.name.clone();
                let run_id = run.id;
                
                app.selected_run = Some(run);
                app.navigate_to(ui::app::Screen::Jobs);
                
                // Load jobs
                app.is_loading = true;
                let tx_clone = tx.clone();
                let client_clone = client.clone();
                
                tokio::spawn(async move {
                    match client_clone.list_jobs_for_run(&owner, &repo_name, run_id).await {
                        Ok(jobs) => {
                            let _ = tx_clone.send(AppEvent::LoadJobs(jobs)).await;
                        }
                        Err(e) => {
                            let _ = tx_clone
                                .send(AppEvent::Error(format!("Failed to load jobs: {}", e)))
                                .await;
                        }
                    }
                });
            }
        }
        ui::app::Screen::Jobs => {
            if let Some(job) = app.get_selected_job() {
                app.selected_job = Some(job.clone());
                app.navigate_to(ui::app::Screen::Steps);
            }
        }
        ui::app::Screen::Steps => {
            if let Some(job) = app.selected_job.clone() {
                let repo = app.selected_repo.as_ref().unwrap().clone();
                let owner = repo.owner.login.clone();
                let repo_name = repo.name.clone();
                let job_id = job.id;
                
                app.navigate_to(ui::app::Screen::Logs);
                
                // Load logs for the entire job
                app.is_loading = true;
                let tx_clone = tx.clone();
                let client_clone = client.clone();
                
                tokio::spawn(async move {
                    match client_clone.get_job_logs(&owner, &repo_name, job_id).await {
                        Ok(logs) => {
                            let _ = tx_clone.send(AppEvent::LoadLogs(logs)).await;
                        }
                        Err(e) => {
                            let _ = tx_clone
                                .send(AppEvent::Error(format!("Failed to load logs: {}", e)))
                                .await;
                        }
                    }
                });
            }
        }
        ui::app::Screen::Logs => {}
    }
}
