<?php
$page_title = "RPHP Demo";
$version = "0.1.0";
$features = ["PHP Interpreter", "HTTP Server", "Static Files", "Superglobals"];
$visitor_name = $_GET["name"] ?? "Guest";
$feature_count = count($features);

header("X-Powered-By: RPHP");

$method = $_SERVER["REQUEST_METHOD"] ?? "N/A";
$host = $_SERVER["HTTP_HOST"] ?? "N/A";
$ua = $_SERVER["HTTP_USER_AGENT"] ?? "N/A";
$sw = $_SERVER["SERVER_SOFTWARE"] ?? "N/A";
?>
<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title><?php echo $page_title; ?></title>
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
            </div>
        </div>
    </nav>

    <header class="hero">
        <h1><?php echo $page_title; ?></h1>
        <p>A PHP interpreter written in Rust, now serving web pages.</p>
        <p class="version">v<?php echo $version; ?></p>
    </header>

    <main>
        <section class="card">
            <h2>Welcome, <?php echo $visitor_name; ?>!</h2>
            <p>This page is rendered by RPHP's embedded HTTP server.</p>
            <p>Try: <a href="/?name=World">/?name=World</a></p>
        </section>

        <section class="card">
            <h2>Features (<?php echo $feature_count; ?>)</h2>
            <ul>
<?php foreach ($features as $feature) { ?>
                <li><?php echo $feature; ?></li>
<?php } ?>
            </ul>
        </section>

        <section class="card">
            <h2>Server Info</h2>
            <table>
                <tr><td>Request Method</td><td><?php echo $method; ?></td></tr>
                <tr><td>Host</td><td><?php echo $host; ?></td></tr>
                <tr><td>User Agent</td><td><?php echo $ua; ?></td></tr>
                <tr><td>Server Software</td><td><?php echo $sw; ?></td></tr>
            </table>
        </section>

        <section class="card">
            <h2>Live Counter</h2>
            <div class="counter">
                <button id="btn-dec">-</button>
                <span id="counter-val">0</span>
                <button id="btn-inc">+</button>
            </div>
        </section>
    </main>

    <footer>
        <p>Powered by RPHP v<?php echo $version; ?> | PHP in Rust</p>
    </footer>

    <script src="/app.js"></script>
</body>
</html>
