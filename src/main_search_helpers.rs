// Search helper functions for vim-style / search

use crate::ui::{App, Screen};

pub fn find_next_match(app: &mut App) {
    if app.search_query.is_empty() {
        return;
    }
    
    let query_lower = app.search_query.to_lowercase();
    
    match app.current_screen {
        Screen::Logs => {
            let lines: Vec<&str> = app.logs.lines().collect();
            let start = app.log_scroll + 1; // Start from next line
            
            for (idx, line) in lines.iter().enumerate().skip(start) {
                if line.to_lowercase().contains(&query_lower) {
                    app.log_scroll = idx;
                    app.search_match_index += 1;
                    return;
                }
            }
            // Wrap around to beginning
            for (idx, line) in lines.iter().enumerate().take(start) {
                if line.to_lowercase().contains(&query_lower) {
                    app.log_scroll = idx;
                    app.search_match_index += 1;
                    return;
                }
            }
        }
        Screen::WorkflowRuns => {
            let start = app.runs_list_state + 1;
            for (idx, run) in app.workflow_runs.iter().enumerate().skip(start) {
                if run.display_title.to_lowercase().contains(&query_lower) 
                    || run.head_branch.as_deref().unwrap_or("").to_lowercase().contains(&query_lower) {
                    app.runs_list_state = idx;
                    app.search_match_index += 1;
                    return;
                }
            }
            // Wrap around
            for (idx, run) in app.workflow_runs.iter().enumerate().take(start) {
                if run.display_title.to_lowercase().contains(&query_lower)
                    || run.head_branch.as_deref().unwrap_or("").to_lowercase().contains(&query_lower) {
                    app.runs_list_state = idx;
                    app.search_match_index += 1;
                    return;
                }
            }
        }
        Screen::Jobs => {
            let start = app.jobs_list_state + 1;
            for (idx, job) in app.jobs.iter().enumerate().skip(start) {
                if job.name.to_lowercase().contains(&query_lower) {
                    app.jobs_list_state = idx;
                    app.search_match_index += 1;
                    return;
                }
            }
            // Wrap around
            for (idx, job) in app.jobs.iter().enumerate().take(start) {
                if job.name.to_lowercase().contains(&query_lower) {
                    app.jobs_list_state = idx;
                    app.search_match_index += 1;
                    return;
                }
            }
        }
        Screen::Steps => {
            if let Some(job) = &app.selected_job {
                let start = app.steps_list_state + 1;
                for (idx, step) in job.steps.iter().enumerate().skip(start) {
                    if step.name.to_lowercase().contains(&query_lower) {
                        app.steps_list_state = idx;
                        app.search_match_index += 1;
                        return;
                    }
                }
                // Wrap around
                for (idx, step) in job.steps.iter().enumerate().take(start) {
                    if step.name.to_lowercase().contains(&query_lower) {
                        app.steps_list_state = idx;
                        app.search_match_index += 1;
                        return;
                    }
                }
            }
        }
        _ => {}
    }
}

pub fn find_prev_match(app: &mut App) {
    if app.search_query.is_empty() {
        return;
    }
    
    let query_lower = app.search_query.to_lowercase();
    
    match app.current_screen {
        Screen::Logs => {
            let lines: Vec<&str> = app.logs.lines().collect();
            let current = app.log_scroll;
            
            // Search backwards from current position
            for idx in (0..current).rev() {
                if lines[idx].to_lowercase().contains(&query_lower) {
                    app.log_scroll = idx;
                    if app.search_match_index > 0 {
                        app.search_match_index -= 1;
                    }
                    return;
                }
            }
            // Wrap around to end
            for idx in (current + 1..lines.len()).rev() {
                if lines[idx].to_lowercase().contains(&query_lower) {
                    app.log_scroll = idx;
                    if app.search_match_index > 0 {
                        app.search_match_index -= 1;
                    }
                    return;
                }
            }
        }
        Screen::WorkflowRuns => {
            let current = app.runs_list_state;
            for idx in (0..current).rev() {
                let run = &app.workflow_runs[idx];
                if run.display_title.to_lowercase().contains(&query_lower)
                    || run.head_branch.as_deref().unwrap_or("").to_lowercase().contains(&query_lower) {
                    app.runs_list_state = idx;
                    if app.search_match_index > 0 {
                        app.search_match_index -= 1;
                    }
                    return;
                }
            }
            // Wrap around
            for idx in (current + 1..app.workflow_runs.len()).rev() {
                let run = &app.workflow_runs[idx];
                if run.display_title.to_lowercase().contains(&query_lower)
                    || run.head_branch.as_deref().unwrap_or("").to_lowercase().contains(&query_lower) {
                    app.runs_list_state = idx;
                    if app.search_match_index > 0 {
                        app.search_match_index -= 1;
                    }
                    return;
                }
            }
        }
        Screen::Jobs => {
            let current = app.jobs_list_state;
            for idx in (0..current).rev() {
                if app.jobs[idx].name.to_lowercase().contains(&query_lower) {
                    app.jobs_list_state = idx;
                    if app.search_match_index > 0 {
                        app.search_match_index -= 1;
                    }
                    return;
                }
            }
            // Wrap around
            for idx in (current + 1..app.jobs.len()).rev() {
                if app.jobs[idx].name.to_lowercase().contains(&query_lower) {
                    app.jobs_list_state = idx;
                    if app.search_match_index > 0 {
                        app.search_match_index -= 1;
                    }
                    return;
                }
            }
        }
        Screen::Steps => {
            if let Some(job) = &app.selected_job {
                let current = app.steps_list_state;
                for idx in (0..current).rev() {
                    if job.steps[idx].name.to_lowercase().contains(&query_lower) {
                        app.steps_list_state = idx;
                        if app.search_match_index > 0 {
                            app.search_match_index -= 1;
                        }
                        return;
                    }
                }
                // Wrap around
                for idx in (current + 1..job.steps.len()).rev() {
                    if job.steps[idx].name.to_lowercase().contains(&query_lower) {
                        app.steps_list_state = idx;
                        if app.search_match_index > 0 {
                            app.search_match_index -= 1;
                        }
                        return;
                    }
                }
            }
        }
        _ => {}
    }
}
