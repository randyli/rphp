<?php
// Test switch/case/default

$x = 2;
switch ($x) {
    case 1:
        echo "one";
        break;
    case 2:
        echo "two";
        break;
    case 3:
        echo "three";
        break;
    default:
        echo "other";
}

// Test default case
$y = 99;
switch ($y) {
    case 1:
        echo "a";
        break;
    default:
        echo "default";
}

// Test string switch
$s = "hello";
switch ($s) {
    case "hello":
        echo "hi";
        break;
    case "bye":
        echo "goodbye";
        break;
}
