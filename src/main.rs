use clap::Parser;
use regex::Regex;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader};

/// Simple CLI text analyzer: lines, words, chars, and word freq.
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Input file to analyze (use '-' for stdin)
    #[arg(value_name = "FILE")]
    file: String,

    /// How many top words to show
    #[arg(short = 'n', long = "top", default_value_t = 10)]
    top: usize,
}

struct Stats {
    lines: usize,
    words: usize,
    chars: usize,
    freq: HashMap<String, usize>,
}

impl Stats {
    fn new() -> Self {
        Self {
            lines: 0,
            words: 0,
            chars: 0,
            freq: HashMap::new(),
        }
    }

    /// Incorporate a single line into the statistics.
    ///
    /// Uses borrowing of `line` (&str) so we don't take ownership of the caller's string.
    fn process_line(&mut self, line: &str, word_re: &Regex) {
        self.lines += 1;
        // char count: counts Unicode scalar values (Rust `char`)
        self.chars += line.chars().count();

        // split on Unicode whitespace, then normalize word tokens
        for token in line.split_whitespace() {
            // Normalize: lowercase and remove non-alphanumeric (preserves unicode letters & numbers)
            // We use a regex to extract word-like sequences (fallback if token contains punctuation)
            let mut found_any = false;
            for cap in word_re.find_iter(token) {
                let w = cap.as_str().to_lowercase();
                if !w.is_empty() {
                    found_any = true;
                    *self.freq.entry(w).or_insert(0) += 1;
                    self.words += 1;
                }
            }

            // If regex didn't find anything (rare), still count the token as a word
            if !found_any {
                let w = token.to_lowercase();
                *self.freq.entry(w).or_insert(0) += 1;
                self.words += 1;
            }
        }
    }
}

/// Analyze an input that implements `BufRead`. Returning Stats allows ownership of the result to be transferred.
fn analyze<R: BufRead>(reader: R) -> io::Result<Stats> {
    // we compile the regex once and borrow a reference throughout processing
    // This regex finds runs of letters/digits (unicode aware)
    let word_re = Regex::new(r"[\p{L}\p{N}]+").expect("valid regex");

    let mut stats = Stats::new();
    let mut line = String::new();
    let mut br = reader;

    loop {
        line.clear();
        let bytes = br.read_line(&mut line)?;
        if bytes == 0 {
            break; // EOF
        }
        // Trim trailing newline only for cleanliness; we still count characters from the line as-is.
        let trimmed = line.trim_end_matches(&['\n', '\r'][..]);
        stats.process_line(trimmed, &word_re);
    }

    Ok(stats)
}

fn print_top(freq: &HashMap<String, usize>, top: usize) {
    let mut vec: Vec<(&String, &usize)> = freq.iter().collect();
    vec.sort_unstable_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    println!("\nTop {} words:", top);
    for (i, (word, count)) in vec.into_iter().take(top).enumerate() {
        println!("{:>2}. {:<20} {}", i + 1, word, count);
    }
}

fn open_input(path: &str) -> io::Result<Box<dyn BufRead>> {
    if path == "-" {
        Ok(Box::new(BufReader::new(io::stdin())))
    } else {
        let f = File::open(path)?;
        Ok(Box::new(BufReader::new(f)))
    }
}

fn main() -> io::Result<()> {
    let args = Args::parse();

    let reader = open_input(&args.file)?;
    let stats = analyze(reader)?;

    println!("File: {}", args.file);
    println!("Lines: {}", stats.lines);
    println!("Words: {}", stats.words);
    println!("Chars: {}", stats.chars);
    println!("Unique words: {}", stats.freq.len());

    print_top(&stats.freq, args.top);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn basic_counts() {
        let s = "Hello world!\nThis is a test.\nHello again.";
        let cursor = Cursor::new(s);
        let stats = analyze(cursor).expect("analyze");
        assert_eq!(stats.lines, 3);
        // Words (Hello, world, This, is, a, test, Hello, again) = 8
        assert_eq!(stats.words, 8);
        // Characters: count of chars in the provided string without extra processing
        // We counted characters as chars on trimmed lines, so compute expected manually:
        let expected_chars: usize = s
            .lines()
            .map(|l| l.chars().count())
            .sum();
        assert_eq!(stats.chars, expected_chars);
        // Frequency for "hello" should be 2
        assert_eq!(*stats.freq.get("hello").unwrap(), 2);
    }
}
