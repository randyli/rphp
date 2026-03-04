<?php
// Advanced switch test: multiple cases, switch in loop

// Switch with first case match
$val = 1;
switch ($val) {
    case 1:
        echo "first";
        break;
    case 2:
        echo "second";
        break;
    default:
        echo "none";
}

// Switch inside a loop
$total = 0;
for ($i = 1; $i <= 3; $i++) {
    switch ($i) {
        case 1:
            $total += 10;
            break;
        case 2:
            $total += 20;
            break;
        case 3:
            $total += 30;
            break;
    }
}
echo $total; // 60

// Switch with default only
$q = "unknown";
switch ($q) {
    default:
        echo "default";
}
