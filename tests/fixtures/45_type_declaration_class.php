<?php
// Test class property and method type declarations

class User {
    public string $name;
    public int $age;

    public function __construct(string $name, int $age) {
        $this->name = $name;
        $this->age = $age;
    }

    public function getInfo(): string {
        return $this->name . " is " . $this->age;
    }

    public function getAge(): int {
        return $this->age;
    }
}

$user = new User("Alice", 30);
echo $user->getInfo();
echo $user->getAge();
