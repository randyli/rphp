<?php
require "67_models.php";

$user = new App\Models\User("Alice");
echo $user->getName();
