<?php
// Auth helper functions for BBS (PHP 8.x modernized)
// Uses: Enums, Match expression for status

// User role enum
enum UserRole: string {
    case Guest = 'guest';
    case Member = 'member';
    case Admin = 'admin';
}

function make_token($username, $timestamp) {
    $raw = $username . "_" . $timestamp . "_" . rand(100000, 999999);
    return md5($raw) . md5($raw . "salt");
}

function hash_password($password) {
    return md5($password . "rphp_bbs_salt_2024");
}

// Check current login status from cookie
$current_user = "";
$current_user_id = 0;
$bbs_token = $_COOKIE["bbs_token"] ?? "";

if (strlen($bbs_token) > 0) {
    $now = time();
    $sess = db_query("SELECT s.user_id, u.username FROM sessions s JOIN users u ON s.user_id = u.id WHERE s.token = ? AND s.expires_at > ?", [$bbs_token, $now]);
    if (count($sess) > 0) {
        $current_user = $sess[0]["username"];
        $current_user_id = intval($sess[0]["user_id"]);
    }
}

$is_logged_in = 0;
if (strlen($current_user) > 0) {
    $is_logged_in = 1;
}
