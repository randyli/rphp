<?php
$page_title = "Database Demo";

$error = "";
$rows = [];
$count = 0;
$insert_result = "";

$method = $_SERVER["REQUEST_METHOD"] ?? "GET";

if ($method === "POST") {
    $action = $_POST["action"] ?? "";
    if ($action === "query") {
        $sql = $_POST["sql"] ?? "";
        if (strlen($sql) > 0) {
            $rows = db_query($sql, []);
            $count = count($rows);
        }
    }
    if ($action === "insert") {
        $title = $_POST["title"] ?? "";
        $content = $_POST["content"] ?? "";
        if (strlen($title) > 0 && strlen($content) > 0) {
            $affected = db_execute("INSERT INTO posts (user_id, title, content) VALUES (?, ?, ?)", [1, $title, $content]);
            $id = db_last_insert_id();
            $insert_result = "Inserted " . $affected . " row(s), last ID = " . $id;
        }
    }
}
?>
<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title><?php echo $page_title; ?> - RPHP Demo</title>
    <link rel="stylesheet" href="/style.css">
</head>
<body>
    <nav>
        <div class="nav-inner">
            <a href="/" class="logo">RPHP BBS</a>
            <div class="nav-links">
                <a href="/">Posts</a>
                <a href="/login.php">Login</a>
                <a href="/register.php">Register</a>
                <a href="/db.php">Database</a>
            </div>
        </div>
    </nav>

    <header class="hero">
        <h1><?php echo $page_title; ?></h1>
        <p>SQLite extension with local file storage.</p>
    </header>

    <main>
        <section class="card full-width">
            <h2>Run a Query</h2>
            <form method="POST" action="/db.php">
                <input type="hidden" name="action" value="query">
                <div class="form-group">
                    <label>SQL Query</label>
                    <input type="text" name="sql" placeholder="SELECT * FROM posts LIMIT 10" required>
                </div>
                <button type="submit" class="btn">Execute</button>
            </form>
<?php if ($count > 0) { ?>
            <div class="result">
                <p>Returned <?php echo $count; ?> row(s)</p>
                <table>
<?php foreach ($rows as $row) { ?>
                    <tr>
<?php foreach ($row as $key => $val) { ?>
                        <td><?php echo $val; ?></td>
<?php } ?>
                    </tr>
<?php } ?>
                </table>
            </div>
<?php } ?>
        </section>

        <section class="card full-width">
            <h2>Insert a Post</h2>
            <form method="POST" action="/db.php">
                <input type="hidden" name="action" value="insert">
                <div class="form-group">
                    <label>Title</label>
                    <input type="text" name="title" placeholder="Hello World" required>
                </div>
                <div class="form-group">
                    <label>Content</label>
                    <textarea name="content" rows="3" placeholder="Post content..."></textarea>
                </div>
                <button type="submit" class="btn">Insert</button>
            </form>
<?php if (strlen($insert_result) > 0) { ?>
            <div class="result"><?php echo $insert_result; ?></div>
<?php } ?>
        </section>

        <section class="card full-width">
            <h2>How It Works</h2>
            <p>This page uses RPHP's extension system. The SQLite extension provides four PHP functions:</p>
            <ul>
                <li><code>db_query($sql, $params)</code> - Execute a SELECT query, returns array of rows</li>
                <li><code>db_execute($sql, $params)</code> - Execute INSERT/UPDATE/DELETE, returns affected row count</li>
                <li><code>db_last_insert_id()</code> - Get the last auto-increment ID</li>
                <li><code>db_row_count()</code> - Get the last affected row count</li>
            </ul>
            <p>The database file is created automatically in the document root. Enable it in <code>rphp.toml</code>:</p>
            <pre>[extensions.sqlite]
enabled = true
path = "rphp.db"</pre>
        </section>
    </main>

    <footer>
        <p>Powered by RPHP | PHP in Rust</p>
    </footer>

    <script src="/app.js"></script>
</body>
</html>
