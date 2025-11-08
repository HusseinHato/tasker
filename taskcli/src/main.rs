use clap::{Args, Parser, Subcommand};
use std::error::Error;
use tasklib::model::*;
use tasklib::store::*;

/// Simple program track task
#[derive(Parser, Debug)]
#[command(name = "tasler", version, about = "Simple task tracker")]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Add a new task
    Add(AddArgs),

    /// List all tasks (sorted by priority desc, then status, then id)
    List,

    /// Mark a task as finished by its id
    Finish { id: u64 },

    /// Delete a task by its id
    Delete { id: u64 },
}

#[derive(Args, Debug)]
struct AddArgs {
    /// Task title (required)
    title: String,

    /// Tags (repeat -t/--tag or comma-separate: --tag a,b,c)
    #[arg(short, long, value_delimiter = ',', num_args = 1..)]
    tag: Vec<String>,

    /// Optional description
    #[arg(short, long)]
    description: Option<String>,

    /// Priority (not-urgent | pretty-urgent | urgent | very-urgent)
    #[arg(short = 'p', long, default_value_t = Priority::NotUrgent)]
    priority: Priority,
}

fn status_weight(s: Status) -> u8 {
    match s {
        Status::InProgress => 0,
        Status::Finished => 1,
    }
}

fn print_tasks(tasks: &[&Task]) {
    // Simple fixed-width columns; adjust as you like
    println!(
        "{:<6}  {:<10}  {:<12}  {:<12}  {}",
        "ID", "Status", "Priority", "Tags", "Title"
    );
    println!("{}", "-".repeat(80));
    for t in tasks {
        let tags = if t.tags.is_empty() {
            String::from("-")
        } else {
            t.tags.join(",")
        };
        println!(
            "{:<6}  {:<10}  {:<12}  {:<12}  {}",
            t.task_id, t.status, t.priority, tags, t.title
        );
        if let Some(desc) = &t.description {
            if !desc.is_empty() {
                println!("        ↳ {}", desc);
            }
        }
    }
}

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let cli = Cli::parse();

    match cli.cmd {
        Command::Add(args) => {
            let (path, mut model) = load_or_init()?;

            let tags: Vec<String> = args.tag.into_iter().collect();

            let id = model.add_task(args.title, tags, Some(args.priority), args.description);

            save_atomically(&path, &model)?;
            println!("Added task #{}.", id);
        }

        Command::List => {
            let (_path, model) = load_or_init()?;
            // sort without mutating the file: make a vec of references
            let mut rows: Vec<&Task> = model.tasks.iter().collect();
            rows.sort_by(|a, b| {
                // priority desc, then status, then id asc
                b.priority.cmp(&a.priority)
                    .then(status_weight(a.status).cmp(&status_weight(b.status)))
                    .then(a.task_id.cmp(&b.task_id))
            });
            print_tasks(&rows);
        }

        Command::Finish { id } => {
            let (path, mut model) = load_or_init()?;
            let task_info = match model.finish_task(id) {
                Some(t) => Some((t.task_id, t.status)),
                None => None,
            };
            
            match task_info {
                Some((task_id, status)) => {
                    save_atomically(&path, &model)?;
                    println!("Marked task #{} as {}.", task_id, status);
                }
                None => eprintln!("No task with id {}.", id),
            }
        }

        Command::Delete { id } => {
            let (path, mut model) = load_or_init()?;
            if model.delete_task(id) {
                save_atomically(&path, &model)?;
                println!("Deleted task #{}.", id);
            } else {
                eprintln!("No task with id {}.", id);
            }
        }
    }

    Ok(())
}
