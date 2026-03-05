<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title><?php echo $page_title; ?> - RPHP BBS</title>
    <link rel="stylesheet" href="/style.css">
</head>
<body>
    <nav>
        <div class="nav-inner">
            <a href="/" class="logo">RPHP BBS</a>
            <div class="nav-links">
                <a href="/">Posts</a>
<?php if ($is_logged_in > 0) { ?>
                <a href="/post.php">New Post</a>
                <a href="/logout.php">Logout (<?php echo htmlspecialchars($current_user); ?>)</a>
<?php } ?>
<?php if ($is_logged_in < 1) { ?>
                <a href="/login.php">Login</a>
                <a href="/register.php">Register</a>
<?php } ?>
            </div>
        </div>
    </nav>
