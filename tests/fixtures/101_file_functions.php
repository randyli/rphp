<?php
// Test Batch 5: File operation functions

$tmpdir = "/tmp/rphp_test_files";

// cleanup from previous runs
if (file_exists($tmpdir)) {
    // clean files
    $files = glob($tmpdir . "/*");
    $i = 0;
    while ($i < count($files)) {
        unlink($files[$i]);
        $i = $i + 1;
    }
    rmdir($tmpdir);
}

// mkdir
if (mkdir($tmpdir)) { echo "mkdir_ok"; } else { echo "mkdir_fail"; }
echo "|";

// is_dir
if (is_dir($tmpdir)) { echo "y"; } else { echo "n"; }
echo "|";

// file_put_contents and file_get_contents
$wrote = file_put_contents($tmpdir . "/test.txt", "Hello World");
echo $wrote;
echo "|";
echo file_get_contents($tmpdir . "/test.txt");
echo "|";

// file_exists, is_file
if (file_exists($tmpdir . "/test.txt")) { echo "exists"; } else { echo "no"; }
if (is_file($tmpdir . "/test.txt")) { echo "file"; } else { echo "no"; }
echo "|";

// filesize
echo filesize($tmpdir . "/test.txt");
echo "|";

// copy
if (copy($tmpdir . "/test.txt", $tmpdir . "/test2.txt")) { echo "copied"; } else { echo "fail"; }
echo file_get_contents($tmpdir . "/test2.txt");
echo "|";

// rename
if (rename($tmpdir . "/test2.txt", $tmpdir . "/test3.txt")) { echo "renamed"; } else { echo "fail"; }
if (file_exists($tmpdir . "/test3.txt")) { echo "y"; } else { echo "n"; }
if (file_exists($tmpdir . "/test2.txt")) { echo "y"; } else { echo "n"; }
echo "|";

// basename, dirname
echo basename("/path/to/file.txt");
echo "|";
echo basename("/path/to/file.txt", ".txt");
echo "|";
echo dirname("/path/to/file.txt");
echo "|";

// pathinfo
$info = pathinfo("/path/to/file.txt");
echo $info["dirname"];
echo $info["basename"];
echo $info["extension"];
echo $info["filename"];
echo "|";

// file (read lines)
file_put_contents($tmpdir . "/lines.txt", "line1\nline2\nline3");
$lines = file($tmpdir . "/lines.txt");
echo count($lines);
echo "|";

// file_put_contents with append
file_put_contents($tmpdir . "/append.txt", "hello");
file_put_contents($tmpdir . "/append.txt", " world", 8);
echo file_get_contents($tmpdir . "/append.txt");
echo "|";

// unlink
if (unlink($tmpdir . "/test.txt")) { echo "del"; } else { echo "fail"; }
if (file_exists($tmpdir . "/test.txt")) { echo "y"; } else { echo "n"; }
echo "|";

// cleanup
unlink($tmpdir . "/test3.txt");
unlink($tmpdir . "/lines.txt");
unlink($tmpdir . "/append.txt");
rmdir($tmpdir);

echo "DONE";
