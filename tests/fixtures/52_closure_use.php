<?php
$prefix = "Hello";
$separator = " ";

$greet = function($name) use ($prefix, $separator) {
    return $prefix . $separator . $name;
};

echo $greet("World");

// Verify value capture (not reference): changing $prefix after creation doesn't affect closure
$prefix = "Goodbye";
echo $greet("World");
