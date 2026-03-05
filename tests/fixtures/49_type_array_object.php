<?php
// Test array and object types

function processArray(array $arr): int {
    return count($arr);
}

function getObject(): object {
    $obj = new stdClass();
    return $obj;
}

$data = [1, 2, 3, 4, 5];
echo processArray($data);
