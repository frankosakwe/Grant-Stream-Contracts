const { ethers } = require("hardhat");

async function main() {
  console.log("Deploying GrantStream contract...");

  const GrantStream = await ethers.getContractFactory("GrantStream");
  const grantStream = await GrantStream.deploy();

  await grantStream.deployed();

  console.log("GrantStream deployed to:", grantStream.address);
  
  // Set up initial DAO authorization (deployer becomes initial DAO)
  const [deployer] = await ethers.getSigners();
  console.log("Deployer/DAO address:", deployer.address);
  
  return grantStream;
}

if (require.main === module) {
  main()
    .then(() => process.exit(0))
    .catch((error) => {
      console.error(error);
      process.exit(1);
    });
}

module.exports = main;
