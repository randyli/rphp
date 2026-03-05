<?php
require "includes/auth.php";

if (strlen($bbs_token) > 0) {
    db_execute("DELETE FROM sessions WHERE token = ?", [$bbs_token]);
}

header("Set-Cookie: bbs_token=; Path=/; HttpOnly; Max-Age=0");
header("Location: /");
http_response_code(302);
