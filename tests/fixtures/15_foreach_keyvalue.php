<?php
// Test: Foreach with key => value syntax (numeric indices)
$numbers = [10, 20, 30];
foreach ($numbers as $index => $value) {
    echo $index;
    echo $value;
}
