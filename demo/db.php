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
        $name = $_POST["name"] ?? "";
        $email = $_POST["email"] ?? "";
        if (strlen($name) > 0) {
            $affected = db_execute("INSERT INTO users (name, email) VALUES (?, ?)", [$name, $email]);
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
            <a href="/" class="logo">RPHP</a>
            <div class="nav-links">
                <a href="/">Home</a>
                <a href="/about.php">About</a>
                <a href="/greet.php">Greet</a>
                <a href="/db.php">Database</a>
            </div>
        </div>
    </nav>

    <header class="hero">
        <h1><?php echo $page_title; ?></h1>
        <p>MySQL extension with connection pooling.</p>
    </header>

    <main>
        <section class="card full-width">
            <h2>Run a Query</h2>
            <form method="POST" action="/db.php">
                <input type="hidden" name="action" value="query">
                <div class="form-group">
                    <label>SQL Query</label>
                    <input type="text" name="sql" placeholder="SELECT * FROM users LIMIT 10" required>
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
            <h2>Insert a User</h2>
            <form method="POST" action="/db.php">
                <input type="hidden" name="action" value="insert">
                <div class="form-group">
                    <label>Name</label>
                    <input type="text" name="name" placeholder="Alice" required>
                </div>
                <div class="form-group">
                    <label>Email</label>
                    <input type="text" name="email" placeholder="alice@example.com">
                </div>
                <button type="submit" class="btn">Insert</button>
            </form>
<?php if (strlen($insert_result) > 0) { ?>
            <div class="result"><?php echo $insert_result; ?></div>
<?php } ?>
        </section>

        <section class="card full-width">
            <h2>How It Works</h2>
            <p>This page uses RPHP's extension system. The MySQL extension provides four PHP functions:</p>
            <ul>
                <li><code>db_query($sql, $params)</code> - Execute a SELECT query, returns array of rows</li>
                <li><code>db_execute($sql, $params)</code> - Execute INSERT/UPDATE/DELETE, returns affected row count</li>
                <li><code>db_last_insert_id()</code> - Get the last auto-increment ID</li>
                <li><code>db_row_count()</code> - Get the last affected row count</li>
            </ul>
            <p>The connection pool is shared across all requests at the server level. Enable it in <code>rphp.toml</code>:</p>
            <pre>[extensions.mysql]
enabled = true
url = "mysql://user:pass@localhost/dbname"
max_connections = 10</pre>
        </section>
    </main>

    <footer>
        <p>Powered by RPHP | PHP in Rust</p>
    </footer>

    <script src="/app.js"></script>
</body>
</html>
