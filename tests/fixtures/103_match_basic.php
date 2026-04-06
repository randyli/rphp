<?php
// Test 103: Match expression (PHP 8)

// Basic match
$x = 2;
$result = match($x) {
    1 => 'one',
    2 => 'two',
    3 => 'three',
    default => 'other',
};
echo $result;

// Multi-value match arm
$y = 3;
$result2 = match($y) {
    1 => 'one',
    2, 3 => 'two or three',
    default => 'other',
};
echo $result2;

// Match as expression in echo
echo match('hello') {
    'hello' => 'greeting',
    'bye' => 'farewell',
    default => 'unknown',
};
