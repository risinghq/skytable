use std::fs;
use std::io::{self, Write};

use skytable_core::save;

#[test]
fn replaces_a_file_only_when_the_whole_write_succeeds() {
    type Writer = fn(&mut dyn Write) -> io::Result<()>;

    let cases: [(&str, Writer, &str, bool); 2] = [
        ("a finished write", |out| out.write_all(b"new"), "new", true),
        (
            "a write that fails half way",
            |out| {
                out.write_all(b"half")?;
                Err(io::Error::other("disk full"))
            },
            "old",
            false,
        ),
    ];

    for (name, write, want, succeeds) in cases {
        let directory = tempfile::tempdir().expect("a scratch directory");
        let path = directory.path().join("table.fits");
        fs::write(&path, "old").expect("an existing file");

        let result = save::replace(&path, |out| write(out));
        let left: Vec<_> = fs::read_dir(directory.path())
            .expect("a readable directory")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();

        assert_eq!(result.is_ok(), succeeds, "{name}: {result:?}");
        assert_eq!(fs::read_to_string(&path).expect("the file"), want, "{name}");
        assert_eq!(left, ["table.fits"], "{name}: no partial file left");
    }
}
