<?php
$page_title = "Register";
require "includes/auth.php";

$error = "";
$success = "";

if ($is_logged_in > 0) {
    header("Location: /");
    http_response_code(302);
}

$method = $_SERVER["REQUEST_METHOD"] ?? "GET";
if ($method === "POST") {
    $username = trim($_POST["username"] ?? "");
    $password = $_POST["password"] ?? "";
    $password2 = $_POST["password2"] ?? "";

    if (strlen($username) < 2) {
        $error = "Username must be at least 2 characters.";
    } elseif (strlen($password) < 4) {
        $error = "Password must be at least 4 characters.";
    } elseif ($password !== $password2) {
        $error = "Passwords do not match.";
    }

    if (strlen($error) < 1) {
        $existing = db_query("SELECT id FROM users WHERE username = ?", [$username]);
        if (count($existing) > 0) {
            $error = "Username already taken.";
        }
    }

    if (strlen($error) < 1) {
        $pw_hash = hash_password($password);
        db_execute("INSERT INTO users (username, password_hash) VALUES (?, ?)", [$username, $pw_hash]);
        $new_id = db_last_insert_id();

        // Auto-login after register
        $now = time();
        $token = make_token($username, $now);
        $expires = $now + 604800;
        db_execute("INSERT INTO sessions (user_id, token, expires_at) VALUES (?, ?, ?)", [$new_id, $token, $expires]);
        $cookie_header = "Set-Cookie: bbs_token=" . $token . "; Path=/; HttpOnly";
        header($cookie_header);
        header("Location: /");
        http_response_code(302);
    }
}

require "includes/header.php";
?>

    <main>
        <section class="card full-width auth-card">
            <h2>Register</h2>
<?php if (strlen($error) > 0) { ?>
            <div class="error"><?php echo htmlspecialchars($error); ?></div>
<?php } ?>
            <form method="POST" action="/register.php">
                <div class="form-group">
                    <label>Username</label>
                    <input type="text" name="username" placeholder="Choose a username" required>
                </div>
                <div class="form-group">
                    <label>Password</label>
                    <input type="password" name="password" placeholder="Choose a password" required>
                </div>
                <div class="form-group">
                    <label>Confirm Password</label>
                    <input type="password" name="password2" placeholder="Repeat your password" required>
                </div>
                <button type="submit" class="btn">Register</button>
            </form>
            <p class="auth-link">Already have an account? <a href="/login.php">Login here</a></p>
        </section>
    </main>

<?php require "includes/footer.php"; ?>
