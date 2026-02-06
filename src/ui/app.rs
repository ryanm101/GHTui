use crate::github::{Job, Repository, WorkflowRun};

#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    RepoSelect,
    WorkflowRuns,
    Jobs,
    Steps,
    Logs,
}

pub struct App {
    pub should_quit: bool,
    pub current_screen: Screen,
    pub screen_stack: Vec<Screen>,

    // Repository selection
    pub repos: Vec<Repository>,
    pub repo_list_state: usize,
    pub selected_repo: Option<Repository>,
    pub repo_filter: String,

    // Workflow runs
    pub workflow_runs: Vec<WorkflowRun>,
    pub runs_list_state: usize,
    pub selected_run: Option<WorkflowRun>,

    // Jobs
    pub jobs: Vec<Job>,
    pub jobs_list_state: usize,
    pub selected_job: Option<Job>,

    // Steps (from selected job)
    pub steps_list_state: usize,

    // Logs
    pub logs: String,
    pub log_scroll: usize,

    // Loading states
    pub is_loading: bool,
    pub error_message: Option<String>,
    
    // Vim mode tracking
    pub last_key_press: Option<char>,
    
    // Search mode
    pub search_mode: bool,
    pub search_query: String,
    pub search_match_index: usize,
}

impl App {
    pub fn new() -> Self {
        Self {
            should_quit: false,
            current_screen: Screen::RepoSelect,
            screen_stack: vec![],

            repos: vec![],
            repo_list_state: 0,
            selected_repo: None,
            repo_filter: String::new(),

            workflow_runs: vec![],
            runs_list_state: 0,
            selected_run: None,

            jobs: vec![],
            jobs_list_state: 0,
            selected_job: None,

            steps_list_state: 0,

            logs: String::new(),
            log_scroll: 0,

            is_loading: false,
            error_message: None,
            last_key_press: None,
            
            search_mode: false,
            search_query: String::new(),
            search_match_index: 0,
        }
    }

    pub fn navigate_to(&mut self, screen: Screen) {
        self.screen_stack.push(self.current_screen.clone());
        self.current_screen = screen;
    }

    pub fn go_back(&mut self) {
        if let Some(previous) = self.screen_stack.pop() {
            self.current_screen = previous;
        } else {
            self.should_quit = true;
        }
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    pub fn move_selection_up(&mut self) {
        let list_state = match self.current_screen {
            Screen::RepoSelect => &mut self.repo_list_state,
            Screen::WorkflowRuns => &mut self.runs_list_state,
            Screen::Jobs => &mut self.jobs_list_state,
            Screen::Steps => &mut self.steps_list_state,
            Screen::Logs => {
                if self.log_scroll > 0 {
                    self.log_scroll -= 1;
                }
                return;
            }
        };

        if *list_state > 0 {
            *list_state -= 1;
        }
    }

    pub fn move_selection_down(&mut self) {
        let (list_state, max_index) = match self.current_screen {
            Screen::RepoSelect => {
                let filtered_count = self.get_filtered_repos().len().saturating_sub(1);
                (&mut self.repo_list_state, filtered_count)
            }
            Screen::WorkflowRuns => {
                (&mut self.runs_list_state, self.workflow_runs.len().saturating_sub(1))
            }
            Screen::Jobs => (&mut self.jobs_list_state, self.jobs.len().saturating_sub(1)),
            Screen::Steps => {
                let steps_count = self
                    .selected_job
                    .as_ref()
                    .map(|j| j.steps.len())
                    .unwrap_or(0)
                    .saturating_sub(1);
                (&mut self.steps_list_state, steps_count)
            }
            Screen::Logs => {
                let max_scroll = self.logs.lines().count().saturating_sub(1);
                if self.log_scroll < max_scroll {
                    self.log_scroll += 1;
                }
                return;
            }
        };

        if *list_state < max_index {
            *list_state += 1;
        }
    }

    pub fn get_selected_repo(&self) -> Option<&Repository> {
        let filtered = self.get_filtered_repos();
        filtered.get(self.repo_list_state).copied()
    }

    pub fn get_selected_run(&self) -> Option<&WorkflowRun> {
        self.workflow_runs.get(self.runs_list_state)
    }

    pub fn get_selected_job(&self) -> Option<&Job> {
        self.jobs.get(self.jobs_list_state)
    }

    // Vim-style navigation helpers
    pub fn jump_to_top(&mut self) {
        match self.current_screen {
            Screen::RepoSelect => self.repo_list_state = 0,
            Screen::WorkflowRuns => self.runs_list_state = 0,
            Screen::Jobs => self.jobs_list_state = 0,
            Screen::Steps => self.steps_list_state = 0,
            Screen::Logs => self.log_scroll = 0,
        }
    }

    pub fn jump_to_bottom(&mut self) {
        match self.current_screen {
            Screen::RepoSelect => {
                let filtered_count = self.get_filtered_repos().len();
                self.repo_list_state = filtered_count.saturating_sub(1);
            }
            Screen::WorkflowRuns => {
                self.runs_list_state = self.workflow_runs.len().saturating_sub(1);
            }
            Screen::Jobs => {
                self.jobs_list_state = self.jobs.len().saturating_sub(1);
            }
            Screen::Steps => {
                if let Some(job) = &self.selected_job {
                    self.steps_list_state = job.steps.len().saturating_sub(1);
                }
            }
            Screen::Logs => {
                let line_count = self.logs.lines().count();
                self.log_scroll = line_count.saturating_sub(1);
            }
        }
    }

    pub fn get_filtered_repos(&self) -> Vec<&Repository> {
        if self.repo_filter.is_empty() {
            self.repos.iter().collect()
        } else {
            let filter_lower = self.repo_filter.to_lowercase();
            self.repos
                .iter()
                .filter(|repo| {
                    repo.full_name.to_lowercase().contains(&filter_lower)
                        || repo.owner.login.to_lowercase().contains(&filter_lower)
                        || repo.name.to_lowercase().contains(&filter_lower)
                })
                .collect()
        }
    }
}
