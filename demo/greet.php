<?php
$page_title = "Greet";
$greeting = "";
$method = $_SERVER["REQUEST_METHOD"] ?? "GET";

if ($method === "POST") {
    $name = $_POST["name"] ?? "";
    $message = $_POST["message"] ?? "";
    if (strlen($name) > 0) {
        $name_upper = strtoupper($name);
        $msg_len = strlen($message);
        $greeting = "Hello, $name_upper! Your message has $msg_len characters.";
    }
}

$who = $_GET["who"] ?? "";
$get_greeting = "";
if (strlen($who) > 0) {
    $get_greeting = "Hey there, $who!";
}

$host = $_SERVER["HTTP_HOST"] ?? "N/A";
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
            </div>
        </div>
    </nav>

    <header class="hero">
        <h1><?php echo $page_title; ?></h1>
        <p>Submit a form and see PHP process the POST data.</p>
    </header>

    <main>
        <section class="card full-width">
            <h2>Say Hello (POST Form)</h2>
            <form method="POST" action="/greet.php">
                <div class="form-group">
                    <label>Your Name</label>
                    <input type="text" name="name" placeholder="Enter your name" required>
                </div>
                <div class="form-group">
                    <label>Message</label>
                    <textarea name="message" rows="3" placeholder="Write something..."></textarea>
                </div>
                <button type="submit" class="btn">Submit</button>
            </form>
<?php if (strlen($greeting) > 0) { ?>
            <div class="result"><?php echo $greeting; ?></div>
<?php } ?>
        </section>

        <section class="card full-width">
            <h2>How It Works</h2>
            <p>When you submit the form, your browser sends an HTTP POST request to /greet.php.</p>
            <p>RPHP's server parses the form body into superglobals, creates a fresh VM, and executes this script.</p>
            <p>The script reads the POST name and message fields, processes them, then renders the result.</p>
        </section>

        <section class="card">
            <h2>Request Info</h2>
            <table>
                <tr><td>Method</td><td><?php echo $method; ?></td></tr>
                <tr><td>Host</td><td><?php echo $host; ?></td></tr>
            </table>
        </section>

        <section class="card">
            <h2>GET Greeting</h2>
            <p>You can also greet via query string:</p>
            <p><a href="/greet.php?who=Rust">/greet.php?who=Rust</a></p>
<?php if (strlen($get_greeting) > 0) { ?>
            <div class="result"><?php echo $get_greeting; ?></div>
<?php } ?>
        </section>
    </main>

    <footer>
        <p>Powered by RPHP | PHP in Rust</p>
    </footer>

    <script src="/app.js"></script>
</body>
</html>
