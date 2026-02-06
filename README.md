# GitHub Actions TUI (ghtui)

A terminal user interface (TUI) for monitoring and viewing GitHub Actions workflows, jobs, and logs.

## Features

- 📋 Browse your GitHub repositories
- 🔄 View workflow runs with status indicators (last 5, last 3 failed, last 3 successful)
- 📊 List jobs for each workflow run (failed jobs shown first)
- 📝 View steps for each job with clear failure indicators
- 📄 Read full logs for any step
- ⌨️ Simple keyboard navigation (vim-style supported)
- 🎨 Color-coded status indicators

## Prerequisites

- Rust 1.70 or later
- A GitHub account with access to repositories with Actions
- GitHub Personal Access Token (PAT) with `repo` and `workflow` scopes

## Installation

### Clone and Build

```bash
git clone <your-repo-url>
cd ghtui
cargo build --release
```

### Create GitHub Personal Access Token

1. Go to [GitHub Settings → Developer Settings → Personal Access Tokens](https://github.com/settings/tokens)
2. Click "Generate new token (classic)"
3. Give it a descriptive name (e.g., "ghtui")
4. Select the following scopes:
   - `repo` (Full control of private repositories)
   - `workflow` (Update GitHub Action workflows)
5. Click "Generate token" and copy the token

### Configure

Create a `config.toml` file in one of these locations:

- Current directory: `./config.toml`
- Home directory: `~/.ghtui/config.toml`

```toml
[github]
# Your GitHub Personal Access Token
token = "ghp_your_token_here"

# Optional: Default organization or user
# default_owner = "your-org"

# Optional: Default repository
# default_repo = "your-repo"
```

You can copy `config.example.toml` as a starting point:

```bash
cp config.example.toml config.toml
# Edit config.toml with your token
```

## Usage

### Running the Application

```bash
cargo run --release
```

Or, after building:

```bash
./target/release/ghtui
```

### Keyboard Controls

#### General Navigation

- `↑` / `k` - Move selection up
- `↓` / `j` - Move selection down
- `Enter` - Select item / Navigate forward
- `Esc` - Go back to previous screen
- `q` - Quit (only from repository selection screen)

#### Screen-Specific

- **Logs Screen**: `↑`/`↓` to scroll through logs line by line

### Navigation Flow

1. **Repository Selection** → Select a repository to monitor
2. **Workflow Runs** → View recent workflow runs
   - Last 5 runs
   - Last 3 failed runs (if not already shown)
   - Last 3 successful runs (if not already shown)
   - At least one run from main/master branch
3. **Jobs** → View all jobs from the selected workflow run
   - Failed jobs appear at the top
4. **Steps** → View all steps from the selected job
   - Failed steps are highlighted in red
5. **Logs** → View the complete log output for the entire job

## How It Works

The TUI connects to the GitHub REST API using your Personal Access Token to:

1. List repositories you have access to
2. Fetch workflow runs for the selected repository
3. Retrieve jobs for a specific workflow run
4. Download and display logs

All API calls are made asynchronously using Tokio, keeping the UI responsive.

## Status Indicators

- ✅ **Success** - Green
- ❌ **Failure** - Red
- ⏳ **In Progress** - Yellow
- ⚪ **Other** - White

## Future Enhancements

- OAuth Device Flow authentication (in addition to PAT)
- Trigger/re-run workflows
- Cancel running jobs
- Filter workflows by branch or status
- Search logs
- Export logs to file

## Troubleshooting

### "Config file not found" error

Make sure you have created `config.toml` in either:

- The current directory where you run `ghtui`
- `~/.ghtui/config.toml`

### "GitHub API error (401)" or authentication errors

- Verify your GitHub token is correct in `config.toml`
- Ensure the token has `repo` and `workflow` scopes
- Check that the token hasn't expired

### No workflow runs shown

- Ensure the repository has GitHub Actions workflows
- Verify you have permission to view the repository's Actions
- Try selecting a different repository

## Tech Stack

- **Rust** - Programming language
- **ratatui** - Terminal UI framework
- **tokio** - Async runtime
- **reqwest** - HTTP client for GitHub API
- **crossterm** - Terminal manipulation

## License

[Your License Here]
