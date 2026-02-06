use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Frame,
};

use super::app::{App, Screen};
use crate::github::{Job, WorkflowRun};

pub fn render(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(3)])
        .split(f.area());

    // Main content area
    match app.current_screen {
        Screen::RepoSelect => render_repo_select(f, app, chunks[0]),
        Screen::WorkflowRuns => render_workflow_runs(f, app, chunks[0]),
        Screen::Jobs => render_jobs(f, app, chunks[0]),
        Screen::Steps => render_steps(f, app, chunks[0]),
        Screen::Logs => render_logs(f, app, chunks[0]),
    }

    // Status bar
    render_status_bar(f, app, chunks[1]);
}

fn render_repo_select(f: &mut Frame, app: &App, area: Rect) {
    // Split into filter box and list
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    // Filter input box
    let filter_text = if app.repo_filter.is_empty() {
        "Type to filter repositories...".to_string()
    } else {
        app.repo_filter.clone()
    };
    
    let filter = Paragraph::new(filter_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Filter"),
        )
        .style(if app.repo_filter.is_empty() {
            Style::default().fg(Color::DarkGray)
        } else {
            Style::default()
        });
    
    f.render_widget(filter, chunks[0]);

    // Get filtered repos
    let filtered_repos = app.get_filtered_repos();
    
    // Create list items with org | repo layout
    let items: Vec<ListItem> = filtered_repos
        .iter()
        .map(|repo| {
            let privacy = if repo.private { " 🔒" } else { "" };
            // Split into org and repo name for cleaner display
            let parts: Vec<&str> = repo.full_name.split('/').collect();
            let (org, repo_name) = if parts.len() == 2 {
                (parts[0], parts[1])
            } else {
                ("", repo.full_name.as_str())
            };
            
            let content = format!("{:20} │ {}{}", org, repo_name, privacy);
            ListItem::new(content)
        })
        .collect();

    let title = format!(
        "Select Repository ({} of {}) (Type to filter, Enter: select, Esc: quit/clear filter)",
        filtered_repos.len(),
        app.repos.len()
    );

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(title))
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        );

    f.render_stateful_widget(
        list,
        chunks[1],
        &mut ratatui::widgets::ListState::default().with_selected(Some(app.repo_list_state)),
    );
}

fn render_workflow_runs(f: &mut Frame, app: &App, area: Rect) {
    let repo_name = app
        .selected_repo
        .as_ref()
        .map(|r| r.full_name.as_str())
        .unwrap_or("Unknown");

    let mut items: Vec<ListItem> = Vec::new();
    let mut display_to_data_index: Vec<usize> = Vec::new(); // Maps display index -> workflow_runs index
    let mut shown_other_header = false; // Track if we've shown the OTHER BRANCHES header
    
    for (idx, run) in app.workflow_runs.iter().enumerate() {
        // Determine if this run is from main/master
        let is_main = run.head_branch.as_deref() == Some("main") 
                   || run.head_branch.as_deref() == Some("master");
        
        // Add section headers
        if idx == 0 && is_main {
            items.push(ListItem::new(Line::from(vec![
                Span::styled("━━━ MAIN/MASTER BRANCH ━━━", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            ])));
            display_to_data_index.push(usize::MAX);
        } else if idx > 0 && !is_main && !shown_other_header {
            let prev_is_main = app.workflow_runs.get(idx - 1)
                .map(|r| r.head_branch.as_deref() == Some("main") || r.head_branch.as_deref() == Some("master"))
                .unwrap_or(false);
            
            // Transition from main to other branches (only show once)
            if prev_is_main {
                items.push(ListItem::new(Line::from(vec![
                    Span::styled("━━━ OTHER BRANCHES ━━━", Style::default().fg(Color::DarkGray))
                ])));
                display_to_data_index.push(usize::MAX);
                shown_other_header = true;
            }
        }
        
        let status_symbol = get_run_status_symbol(run);
        let branch = run.head_branch.as_deref().unwrap_or("unknown");
        let time = run.created_at.format("%m-%d %H:%M");
        
        // Create a more structured display with branch prominently shown
        let line = Line::from(vec![
            Span::styled(
                format!("{} ", status_symbol),
                if run.is_failure() {
                    Style::default().fg(Color::Red)
                } else if run.is_success() {
                    Style::default().fg(Color::Green)
                } else {
                    Style::default().fg(Color::Yellow)
                },
            ),
            Span::styled(
                format!("[{:15}] ", branch),
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("{:40} ", 
                if run.display_title.len() > 40 {
                    format!("{}...", &run.display_title[..37])
                } else {
                    run.display_title.clone()
                }
            )),
            Span::styled(
                format!("{}", time),
                Style::default().fg(Color::DarkGray),
            ),
        ]);
        
        items.push(ListItem::new(line));
        display_to_data_index.push(idx);
    }

    // Calculate display selection index (accounting for header rows)
    let display_selected = if app.runs_list_state < app.workflow_runs.len() {
        // Find the display index for this data index
        display_to_data_index.iter()
            .position(|&data_idx| data_idx == app.runs_list_state)
            .unwrap_or(0)
    } else {
        0
    };

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!("Workflow Runs - {} (↑/↓: navigate, Enter: view jobs, Esc: back)", repo_name)),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        );

    f.render_stateful_widget(
        list,
        area,
        &mut ratatui::widgets::ListState::default().with_selected(Some(display_selected)),
    );
}

fn render_jobs(f: &mut Frame, app: &App, area: Rect) {
    let run_title = app
        .selected_run
        .as_ref()
        .map(|r| r.display_title.as_str())
        .unwrap_or("Unknown");

    let items: Vec<ListItem> = app
        .jobs
        .iter()
        .map(|job| {
            let status_symbol = get_job_status_symbol(job);
            let duration = job
                .duration_seconds()
                .map(|d| format!("({}s)", d))
                .unwrap_or_else(|| "".to_string());

            let content = format!("{} {} {}", status_symbol, job.name, duration);

            let style = if job.is_failed() {
                Style::default().fg(Color::Red)
            } else if job.conclusion.as_deref() == Some("success") {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::Yellow)
            };

            ListItem::new(content).style(style)
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!("Jobs - {} (Enter to view steps, Esc to go back)", run_title)),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        );

    f.render_stateful_widget(
        list,
        area,
        &mut ratatui::widgets::ListState::default().with_selected(Some(app.jobs_list_state)),
    );
}

fn render_steps(f: &mut Frame, app: &App, area: Rect) {
    let job_name = app
        .selected_job
        .as_ref()
        .map(|j| j.name.as_str())
        .unwrap_or("Unknown");

    let steps = if let Some(job) = &app.selected_job {
        &job.steps[..]
    } else {
        &[]
    };

    let items: Vec<ListItem> = steps
        .iter()
        .map(|step| {
            let status_symbol = if step.is_failed() {
                "❌"
            } else if step.conclusion.as_deref() == Some("success") {
                "✅"
            } else {
                "⏳"
            };

            let content = format!("{}. {} {}", step.number, status_symbol, step.name);

            let style = if step.is_failed() {
                Style::default()
                    .fg(Color::Red)
                    .add_modifier(Modifier::BOLD)
            } else if step.conclusion.as_deref() == Some("success") {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::Yellow)
            };

            ListItem::new(content).style(style)
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!("Steps - {} (Enter to view logs, Esc to go back)", job_name)),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        );

    f.render_stateful_widget(
        list,
        area,
        &mut ratatui::widgets::ListState::default().with_selected(Some(app.steps_list_state)),
    );
}

fn render_logs(f: &mut Frame, app: &App, area: Rect) {
    let job_name = app
        .selected_job
        .as_ref()
        .map(|j| j.name.as_str())
        .unwrap_or("Unknown");

    let step_name = app
        .selected_job
        .as_ref()
        .and_then(|j| j.steps.get(app.steps_list_state))
        .map(|s| s.name.as_str())
        .unwrap_or("Unknown");

    let log_lines: Vec<Line> = app
        .logs
        .lines()
        .skip(app.log_scroll)
        .map(|line| {
            let line_lower = line.to_lowercase();
            // Highlight error lines in red
            if line_lower.contains("error") || line_lower.contains("fatal") || line_lower.contains("fail") {
                Line::from(Span::styled(
                    line.to_string(),
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                ))
            }
            // Highlight warning lines in yellow
            else if line_lower.contains("warn") || line_lower.contains("warning") {
                Line::from(Span::styled(
                    line.to_string(),
                    Style::default().fg(Color::Yellow),
                ))
            }
            // Highlight success lines in green
            else if line_lower.contains("success") || line_lower.contains("✓") {
                Line::from(Span::styled(
                    line.to_string(),
                    Style::default().fg(Color::Green),
                ))
            }
            // Highlight info/section lines in cyan
            else if line_lower.contains("info") || line.starts_with("##") {
                Line::from(Span::styled(
                    line.to_string(),
                    Style::default().fg(Color::Cyan),
                ))
            }
            // Regular lines
            else {
                Line::from(line.to_string())
            }
        })
        .collect();

    let paragraph = Paragraph::new(log_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(
                    "Logs - {} / {} (↑/↓ or PgUp/PgDn to scroll, Esc to go back)",
                    job_name, step_name
                )),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(paragraph, area);
}

fn render_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let mut status_text = vec![];

    if app.is_loading {
        status_text.push(Span::styled(
            " Loading... ",
            Style::default().fg(Color::Yellow),
        ));
    }

    if let Some(ref error) = app.error_message {
        status_text.push(Span::styled(
            format!(" Error: {} ", error),
            Style::default().fg(Color::Red),
        ));
    }

    let help_text = match app.current_screen {
        Screen::RepoSelect => " Esc: quit | ↑/↓: navigate | Enter: select | Type to filter ",
        Screen::WorkflowRuns | Screen::Jobs | Screen::Steps => {
            " Esc: back | ↑/↓ or k/j: navigate | Enter: select | PgUp/PgDn: fast scroll | /: search | gg/G: top/bottom "
        }
        Screen::Logs => " Esc: back | ↑/↓ or k/j: scroll | PgUp/PgDn: fast scroll | /: search | gg/G: top/bottom ",
    };

    status_text.push(Span::raw(help_text));

    // Show search mode indicator if active
    if app.search_mode {
        status_text.push(Span::raw("  "));
        status_text.push(Span::styled(
            format!("🔍 /{}", app.search_query),
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ));
        status_text.push(Span::styled(
            " (n: next, N: prev, Esc: cancel)",
            Style::default().fg(Color::DarkGray),
        ));
    }

    let status = Paragraph::new(Line::from(status_text)).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray)),
    );

    f.render_widget(status, area);
}

fn get_run_status_symbol(run: &WorkflowRun) -> &'static str {
    if run.is_success() {
        "✅"
    } else if run.is_failure() {
        "❌"
    } else if run.is_in_progress() {
        "⏳"
    } else {
        "⚪"
    }
}

fn get_job_status_symbol(job: &Job) -> &'static str {
    if job.is_failed() {
        "❌"
    } else if job.conclusion.as_deref() == Some("success") {
        "✅"
    } else if job.status == "in_progress" || job.status == "queued" {
        "⏳"
    } else {
        "⚪"
    }
}
