<?php
$double = function($x) {
    return $x * 2;
};

$greet = function($name) {
    return "Hello " . $name;
};

echo $double(5);
echo $greet("World");
