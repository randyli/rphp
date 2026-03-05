<?php
// Test isset, empty, unset

// isset: checks if variable is set and not null
$x = 42;
if (isset($x)) {
    echo "set";
}

$y = null;
if (!isset($y)) {
    echo "notset";
}

// empty: checks if value is empty
$a = "";
if (empty($a)) {
    echo "empty1";
}

$b = 0;
if (empty($b)) {
    echo "empty2";
}

$c = "hello";
if (!empty($c)) {
    echo "notempty";
}

// unset: removes variable
$z = "bye";
unset($z);
if (!isset($z)) {
    echo "unset";
}
